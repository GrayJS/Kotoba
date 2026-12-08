use crate::config::{Config, INDEX_MODEL};
use crate::ollama_setup_runtime::{
    find_ollama, install_ollama, probe_local_ollama, pull_index, start_ollama,
};
use crate::types::LocalSetupState;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use url::Url;

pub fn initial_local_setup() -> LocalSetupState {
    LocalSetupState {
        status: "idle".to_string(),
        busy: false,
        eligible: false,
        has_runtime: false,
        has_model: false,
        stage: "detect".to_string(),
        label: "等待检测本机翻译环境".to_string(),
        percent: None,
        completed_bytes: None,
        total_bytes: None,
        error: None,
    }
}

pub fn default_local_configuration(config: &Config) -> bool {
    let Ok(url) = Url::parse(&config.ollama.base_url) else {
        return false;
    };
    let host_ok = matches!(
        url.host_str(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    );
    config.translation.provider == "ollama"
        && host_ok
        && url.scheme() == "http"
        && url.port() == Some(11434)
        && matches!(url.path(), "/" | "")
        && config.ollama.model == INDEX_MODEL
}

pub struct LocalSetupManager {
    value: Arc<Mutex<LocalSetupState>>,
    cancelled: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    local_app_data: PathBuf,
    downloads_dir: PathBuf,
    notify: Arc<dyn Fn(LocalSetupState) + Send + Sync>,
}

impl LocalSetupManager {
    pub fn new<F>(local_app_data: PathBuf, downloads_dir: PathBuf, notify: F) -> Self
    where
        F: Fn(LocalSetupState) + Send + Sync + 'static,
    {
        Self {
            value: Arc::new(Mutex::new(initial_local_setup())),
            cancelled: Arc::new(Mutex::new(None)),
            local_app_data,
            downloads_dir,
            notify: Arc::new(notify),
        }
    }

    async fn update(&self, next: LocalSetupState) {
        *self.value.lock().await = next.clone();
        (self.notify)(next);
    }

    pub async fn detect(&self, config: Config) {
        {
            if self.value.lock().await.busy {
                return;
            }
        }
        let mut s = initial_local_setup();
        s.status = "detecting".into();
        s.busy = true;
        s.stage = "detect".into();
        s.label = "检测本机 Ollama 与 Index 模型".into();
        self.update(s.clone()).await;

        let eligible = default_local_configuration(&config);
        if !eligible {
            s.status = "custom".into();
            s.busy = false;
            s.eligible = false;
            s.label = "当前使用自定义服务或模型，保留现有配置，无需准备默认环境".into();
            self.update(s).await;
            return;
        }
        s.eligible = true;

        let probe = probe_local_ollama().await.ok();
        let has_runtime = probe.is_some() || find_ollama(&self.local_app_data).await.is_some();
        let has_model = probe.unwrap_or(false);
        s.busy = false;
        s.has_runtime = has_runtime;
        s.has_model = has_model;
        if let Some(has_m) = probe {
            s.status = if has_m { "ready" } else { "missing-model" }.into();
            s.label = if has_m {
                "本机 Ollama 与 Index 已就绪，现有模型已复用"
            } else {
                "已检测到 Ollama，尚未安装默认 Index 翻译模型"
            }
            .into();
        } else if has_runtime {
            s.status = "stopped".into();
            s.label = "已安装 Ollama，服务尚未启动；点击即可启动并准备模型".into();
        } else {
            s.status = "missing-runtime".into();
            s.label = "缺少 Ollama，点击即可安装 Ollama 与 Index 翻译模型".into();
        }
        self.update(s).await;
    }

    pub async fn prepare<FConfigure>(&self, config: Config, configure: FConfigure) -> Result<(), String>
    where
        FConfigure: FnOnce() -> Result<(), String>,
    {
        if self.value.lock().await.busy {
            return Err("当前正在检测或准备本机环境，请稍候".to_string());
        }
        if !default_local_configuration(&config) {
            return Err("当前使用自定义服务或模型，请保留现有配置；一键安装仅用于默认本机 Ollama + Index".to_string());
        }

        let cancel_flag = Arc::new(AtomicBool::new(false));
        *self.cancelled.lock().await = Some(cancel_flag.clone());

        let mut cur = LocalSetupState {
            status: "installing".into(),
            busy: true,
            eligible: true,
            has_runtime: false,
            has_model: false,
            stage: "detect".into(),
            label: "检测并复用现有本机环境".into(),
            percent: None,
            completed_bytes: None,
            total_bytes: None,
            error: None,
        };
        self.update(cur.clone()).await;

        let notify_progress = |p: crate::setup_download::SetupProgressEvent| {
            let st = LocalSetupState {
                status: "installing".into(),
                busy: true,
                eligible: true,
                has_runtime: true,
                has_model: false,
                stage: p.stage,
                label: p.label,
                percent: p.percent,
                completed_bytes: p.completed_bytes,
                total_bytes: p.total_bytes,
                error: None,
            };
            (self.notify)(st);
        };

        let result: Result<(), String> = async {
            let mut probe = probe_local_ollama().await.ok();
            if probe.is_none() {
                let exe = match find_ollama(&self.local_app_data).await {
                    Some(e) => e,
                    None => {
                        install_ollama(
                            &self.downloads_dir,
                            &self.local_app_data,
                            &notify_progress,
                            cancel_flag.clone(),
                        )
                        .await?
                    }
                };
                cur.has_runtime = true;
                cur.stage = "service-start".into();
                cur.label = "正在启动本机 Ollama（仅监听 127.0.0.1）".into();
                self.update(cur.clone()).await;
                start_ollama(&exe, cancel_flag.clone()).await?;
                probe = Some(probe_local_ollama().await?);
            }
            let has_model = probe.unwrap_or(false);
            cur.has_runtime = true;
            cur.has_model = has_model;
            if !has_model {
                pull_index(&notify_progress, cancel_flag.clone()).await?;
            }
            cur.stage = "model-verify".into();
            cur.label = "验证 Index 模型是否完整可用".into();
            self.update(cur.clone()).await;
            if !probe_local_ollama().await.unwrap_or(false) {
                return Err("下载结束后未检测到 Index 模型，请重试".to_string());
            }
            cur.has_model = true;
            cur.stage = "configure".into();
            cur.label = "自动配置本机地址与 Index 模型".into();
            self.update(cur.clone()).await;
            configure()?;
            Ok(())
        }
        .await;

        *self.cancelled.lock().await = None;

        match result {
            Ok(()) => {
                cur.status = "ready".into();
                cur.busy = false;
                cur.stage = "complete".into();
                cur.label = "Ollama + Index 已准备并自动配置，可继续检查识别模型".into();
                self.update(cur).await;
                Ok(())
            }
            Err(e) => {
                let aborted = cancel_flag.load(Ordering::Relaxed) || e == "ABORTED";
                cur.status = "error".into();
                cur.busy = false;
                cur.percent = None;
                cur.completed_bytes = None;
                cur.total_bytes = None;
                cur.label = if aborted {
                    "已取消下载，可以重试继续".into()
                } else {
                    "本机翻译环境准备失败，可重试".into()
                };
                cur.error = if aborted { None } else { Some(e) };
                self.update(cur).await;
                Ok(())
            }
        }
    }

    pub async fn cancel(&self) {
        if let Some(flag) = self.cancelled.lock().await.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}
