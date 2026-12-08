use crate::config::Config;
use crate::ollama::translate;
use crate::types::{Subtitle, Transcript};
use chrono::Utc;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::{mpsc, Mutex};

pub fn percentile(values: &[u64], p: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let rank = (p * sorted.len() as f64).ceil() as isize - 1;
    let idx = rank.clamp(0, (sorted.len() - 1) as isize) as usize;
    sorted[idx]
}

struct QueueInner {
    session: Option<String>,
    pending: VecDeque<Transcript>,
    context: Vec<(u64, String, String)>,
    cache: HashMap<u64, (String, String)>,
    cache_order: VecDeque<u64>,
    busy: bool,
}

#[derive(Clone)]
pub struct TranslationQueue {
    inner: Arc<Mutex<QueueInner>>,
    notify_tx: mpsc::UnboundedSender<()>,
}

impl TranslationQueue {
    pub fn new<FResult, FDropped, FConfig>(
        get_config_and_key: FConfig,
        on_result: FResult,
        on_dropped: FDropped,
    ) -> Self
    where
        FConfig: Fn() -> (Config, String) + Send + Sync + 'static,
        FResult: Fn(Subtitle) + Send + Sync + 'static,
        FDropped: Fn() + Send + Sync + 'static,
    {
        let inner = Arc::new(Mutex::new(QueueInner {
            session: None,
            pending: VecDeque::new(),
            context: Vec::new(),
            cache: HashMap::new(),
            cache_order: VecDeque::new(),
            busy: false,
        }));
        let (notify_tx, mut notify_rx) = mpsc::unbounded_channel();
        let inner_bg = inner.clone();
        let on_result = Arc::new(on_result);
        let get_config_and_key = Arc::new(get_config_and_key);
        let _ = &on_dropped;

        tauri::async_runtime::spawn(async move {
            while notify_rx.recv().await.is_some() {
                loop {
                    let item_opt = {
                        let mut guard = inner_bg.lock().await;
                        if guard.busy {
                            None
                        } else if let Some(item) = guard.pending.pop_front() {
                            if guard.session.as_deref() == Some(item.session.as_str()) {
                                guard.busy = true;
                                Some((
                                    item.clone(),
                                    guard.cache.get(&item.id).cloned(),
                                    guard
                                        .context
                                        .iter()
                                        .filter(|(id, _, _)| *id < item.id)
                                        .map(|(_, j, c)| (j.clone(), c.clone()))
                                        .collect::<Vec<_>>(),
                                ))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };

                    let Some((item, cached, ctx)) = item_opt else {
                        break;
                    };

                    let started = Instant::now();
                    let (cfg, key) = get_config_and_key();
                    let (chinese, error) = match cached {
                        Some((ref j, ref c)) if j == &item.japanese => (c.clone(), None),
                        _ => match translate(
                            &cfg,
                            &item.japanese,
                            &ctx,
                            &key,
                            item.source_language.as_deref(),
                        )
                        .await
                        {
                            Ok(text) if !text.trim().is_empty() => (text.trim().to_string(), None),
                            Ok(_) => (String::new(), Some("模型返回了空译文".to_string())),
                            Err(e) => (String::new(), Some(e)),
                        },
                    };

                    let still_valid = {
                        let mut guard = inner_bg.lock().await;
                        guard.busy = false;
                        let valid = guard.session.as_deref() == Some(item.session.as_str());
                        if valid && error.is_none() {
                            guard.cache.insert(item.id, (item.japanese.clone(), chinese.clone()));
                            guard.cache_order.push_back(item.id);
                            while guard.cache.len() > 6 {
                                if let Some(old_id) = guard.cache_order.pop_front() {
                                    guard.cache.remove(&old_id);
                                }
                            }
                            if item.is_final != Some(false) {
                                guard.context.retain(|(id, _, _)| *id != item.id);
                                guard.context.push((item.id, item.japanese.clone(), chinese.clone()));
                                guard.context.sort_by_key(|(id, _, _)| *id);
                                if guard.context.len() > 2 {
                                    let drain = guard.context.len() - 2;
                                    guard.context.drain(0..drain);
                                }
                            }
                        }
                        valid
                    };

                    if still_valid {
                        let now = Utc::now().timestamp_millis();
                        let sub = Subtitle {
                            session: item.session,
                            id: item.id,
                            japanese: item.japanese,
                            chinese,
                            ended_at: item.ended_at,
                            latency_ms: (now - item.ended_at).max(0) as u64,
                            error,
                            revision: item.revision,
                            is_final: item.is_final,
                            translated_revision: Some(item.revision.unwrap_or(1)),
                            translation_pending: Some(false),
                            source_language: item.source_language,
                            target_language: item.target_language,
                            started_at: item.started_at,
                            first_text_ms: item.first_text_ms,
                            first_chinese_ms: None,
                            recognition_ms: item.recognition_ms,
                            translation_ms: Some(started.elapsed().as_millis() as u64),
                            queue_ms: item.queue_ms,
                        };
                        on_result(sub);
                    }
                }
            }
        });

        Self { inner, notify_tx }
    }

    pub async fn reset(&self, session: Option<String>) {
        let mut guard = self.inner.lock().await;
        guard.session = session;
        guard.pending.clear();
        guard.context.clear();
        guard.cache.clear();
        guard.cache_order.clear();
    }

    pub async fn add<FDropped: FnOnce()>(&self, transcript: Transcript, on_dropped: FDropped) {
        let mut dropped = false;
        {
            let mut guard = self.inner.lock().await;
            if guard.session.as_deref() != Some(transcript.session.as_str()) {
                return;
            }
            if let Some(existing) = guard.pending.iter_mut().find(|i| i.id == transcript.id) {
                if transcript.revision.unwrap_or(1) > existing.revision.unwrap_or(1) {
                    *existing = transcript;
                }
                return;
            }
            guard
                .pending
                .retain(|i| i.is_final != Some(false) || i.id >= transcript.id);
            if guard.pending.len() >= 3 {
                guard.pending.pop_front();
                dropped = true;
            }
            guard.pending.push_back(transcript);
        }
        if dropped {
            on_dropped();
        }
        let _ = self.notify_tx.send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_nearest_rank() {
        assert_eq!(percentile(&[], 0.95), 0);
        assert_eq!(percentile(&[100, 200, 300, 400, 500], 0.5), 300);
        assert_eq!(percentile(&[100, 200, 300, 400, 500], 0.95), 500);
    }
}
