use crate::types::{Subtitle, Transcript};
use chrono::Utc;

pub fn receive_transcript(current: Option<&Subtitle>, item: Transcript) -> Subtitle {
    let revision = item.revision.unwrap_or(1);
    let same = current
        .map(|c| c.session == item.session && c.id == item.id)
        .unwrap_or(false);
    if let Some(c) = current {
        if c.session == item.session && (c.id > item.id || (same && c.revision.unwrap_or(1) >= revision)) {
            return c.clone();
        }
    }
    Subtitle {
        session: item.session,
        id: item.id,
        japanese: item.japanese,
        chinese: if same {
            current.unwrap().chinese.clone()
        } else {
            String::new()
        },
        ended_at: item.ended_at,
        latency_ms: if same { current.unwrap().latency_ms } else { 0 },
        error: None,
        revision: Some(revision),
        is_final: item.is_final,
        translated_revision: Some(if same {
            current.unwrap().translated_revision.unwrap_or(0)
        } else {
            0
        }),
        translation_pending: Some(true),
        source_language: item.source_language,
        target_language: item.target_language,
        started_at: item.started_at,
        first_text_ms: item.first_text_ms,
        first_chinese_ms: if same {
            current.unwrap().first_chinese_ms
        } else {
            None
        },
        recognition_ms: item.recognition_ms,
        translation_ms: if same {
            current.unwrap().translation_ms
        } else {
            None
        },
        queue_ms: item.queue_ms,
    }
}

pub fn receive_translation(current: Option<&Subtitle>, result: Subtitle) -> Subtitle {
    let Some(curr) = current else {
        return result;
    };
    if curr.session != result.session {
        return result;
    }
    if curr.id > result.id {
        return curr.clone();
    }
    if curr.id < result.id {
        return result;
    }
    let revision = result.revision.unwrap_or(1);
    if curr.translated_revision.unwrap_or(0) > revision {
        return curr.clone();
    }
    let now = Utc::now().timestamp_millis();
    let first_chinese_ms = curr.first_chinese_ms.or_else(|| {
        if !result.chinese.is_empty() {
            result.started_at.map(|s| (now - s).max(0) as u64)
        } else {
            None
        }
    });
    Subtitle {
        chinese: result.chinese,
        error: result.error,
        translated_revision: Some(revision),
        translation_pending: Some(revision < curr.revision.unwrap_or(1)),
        latency_ms: result.latency_ms,
        translation_ms: result.translation_ms,
        first_chinese_ms,
        ..curr.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_prior_translation_during_revision() {
        let t1 = Transcript {
            session: "s1".into(),
            id: 1,
            japanese: "こん".into(),
            ended_at: 1000,
            revision: Some(1),
            is_final: Some(false),
            started_at: Some(900),
            first_text_ms: Some(100),
            recognition_ms: None,
            queue_ms: None,
            source_language: Some("ja".into()),
            target_language: Some("zh-CN".into()),
        };
        let s1 = receive_transcript(None, t1);
        let mut tr = s1.clone();
        tr.chinese = "你好".into();
        let s2 = receive_translation(Some(&s1), tr);
        let t2 = Transcript {
            session: "s1".into(),
            id: 1,
            japanese: "こんにちは".into(),
            ended_at: 1200,
            revision: Some(2),
            is_final: Some(true),
            started_at: Some(900),
            first_text_ms: Some(100),
            recognition_ms: None,
            queue_ms: None,
            source_language: Some("ja".into()),
            target_language: Some("zh-CN".into()),
        };
        let s3 = receive_transcript(Some(&s2), t2);
        assert_eq!(s3.japanese, "こんにちは");
        assert_eq!(s3.chinese, "你好");
        assert_eq!(s3.translation_pending, Some(true));
    }
}
