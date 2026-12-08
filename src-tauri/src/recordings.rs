use crate::config::save_json;
use crate::types::{RecordingEntry, RecordingSessionRecord, Subtitle};
use chrono::{DateTime, Local, TimeZone};
use std::fs;
use std::path::{Path, PathBuf};

fn sanitize_folder_part(name: &str) -> String {
    let trimmed = name
        .trim()
        .strip_suffix(".exe")
        .or_else(|| name.trim().strip_suffix(".EXE"))
        .unwrap_or(name.trim());
    let cleaned: String = trimmed
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') || !c.is_ascii() {
                c
            } else {
                '_'
            }
        })
        .collect();
    let compact = cleaned.trim().replace(' ', "_");
    if compact.is_empty() {
        "app".to_string()
    } else {
        compact.chars().take(32).collect()
    }
}

fn format_clock(ms: i64) -> String {
    match Local.timestamp_millis_opt(ms).single() {
        Some(dt) => dt.format("%H:%M:%S").to_string(),
        None => Local::now().format("%H:%M:%S").to_string(),
    }
}

pub struct ActiveRecorder {
    record: RecordingSessionRecord,
}

impl ActiveRecorder {
    pub fn start(
        root_dir: &Path,
        app_name: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<(Self, PathBuf), String> {
        fs::create_dir_all(root_dir).map_err(|e| format!("创建记录目录失败：{e}"))?;
        let now: DateTime<Local> = Local::now();
        let stamp = now.format("%Y-%m-%d_%H-%M-%S").to_string();
        let safe_app = sanitize_folder_part(app_name);
        let folder_name = format!("{stamp}_{safe_app}");
        let dir = root_dir.join(&folder_name);
        fs::create_dir_all(&dir).map_err(|e| format!("创建本次记录目录失败：{e}"))?;

        let audio_path = dir.join("audio.wav");
        let markdown_path = dir.join("transcript.md");

        let record = RecordingSessionRecord {
            id: folder_name.clone(),
            folder_name,
            dir_path: dir.to_string_lossy().to_string(),
            app_name: app_name.to_string(),
            started_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
            source_lang: source_lang.to_string(),
            target_lang: target_lang.to_string(),
            audio_path: audio_path.to_string_lossy().to_string(),
            markdown_path: markdown_path.to_string_lossy().to_string(),
            has_audio: false,
            entries: Vec::new(),
        };

        let recorder = Self { record };
        recorder.flush()?;
        Ok((recorder, audio_path))
    }

    pub fn dir_path(&self) -> &str {
        &self.record.dir_path
    }

    pub fn append_subtitle(&mut self, sub: &Subtitle) -> Result<(), String> {
        let entry = RecordingEntry {
            id: sub.id,
            time: format_clock(sub.ended_at),
            ended_at: sub.ended_at,
            source_language: sub
                .source_language
                .clone()
                .unwrap_or_else(|| self.record.source_lang.clone()),
            target_language: sub
                .target_language
                .clone()
                .unwrap_or_else(|| self.record.target_lang.clone()),
            source: sub.japanese.clone(),
            target: sub.chinese.clone(),
        };
        if let Some(existing) = self.record.entries.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        } else {
            self.record.entries.push(entry);
            self.record.entries.sort_by_key(|e| e.id);
        }
        self.flush()
    }

    pub fn flush(&self) -> Result<(), String> {
        let dir = Path::new(&self.record.dir_path);
        let json_path = dir.join("transcript.json");
        let md_path = dir.join("transcript.md");

        let mut to_save = self.record.clone();
        to_save.has_audio = fs::metadata(&to_save.audio_path)
            .map(|m| m.is_file() && m.len() > 44)
            .unwrap_or(false);
        save_json(&json_path, &to_save)?;

        let mut md = String::new();
        md.push_str("# 随译 LiveSub 监听记录\n\n");
        md.push_str(&format!("- **应用**：{}\n", to_save.app_name));
        md.push_str(&format!("- **开始时间**：{}\n", to_save.started_at));
        md.push_str(&format!(
            "- **语言方向**：{} → {}\n",
            to_save.source_lang, to_save.target_lang
        ));
        md.push_str("- **录音文件**：`audio.wav`\n\n---\n\n");

        for item in &to_save.entries {
            md.push_str(&format!("### [{}]\n", item.time));
            md.push_str(&format!("- **原文**：{}\n", item.source));
            md.push_str(&format!("- **译文**：{}\n\n", item.target));
        }
        fs::write(&md_path, md).map_err(|e| format!("保存双语文本失败：{e}"))?;
        Ok(())
    }
}

pub fn list_recordings(root_dir: &Path) -> Vec<RecordingSessionRecord> {
    let Ok(entries) = fs::read_dir(root_dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let json_path = path.join("transcript.json");
        let Ok(raw) = fs::read_to_string(&json_path) else {
            continue;
        };
        let Ok(mut record) = serde_json::from_str::<RecordingSessionRecord>(&raw) else {
            continue;
        };
        record.dir_path = path.to_string_lossy().to_string();
        let audio = path.join("audio.wav");
        let md = path.join("transcript.md");
        record.audio_path = audio.to_string_lossy().to_string();
        record.markdown_path = md.to_string_lossy().to_string();
        record.has_audio = fs::metadata(&audio)
            .map(|m| m.is_file() && m.len() > 44)
            .unwrap_or(false);
        list.push(record);
    }
    list.sort_by(|a, b| b.folder_name.cmp(&a.folder_name));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_bilingual_markdown_and_json_and_lists_records() {
        let root = std::env::temp_dir().join(format!("livesub-rec-test-{}", uuid::Uuid::new_v4()));
        let (mut rec, _audio) = ActiveRecorder::start(&root, "chrome.exe", "ja", "zh-CN").unwrap();
        let sub = Subtitle {
            session: "s1".into(),
            id: 1,
            japanese: "こんにちは".into(),
            chinese: "你好".into(),
            ended_at: 1700000000000,
            latency_ms: 400,
            error: None,
            revision: Some(1),
            is_final: Some(true),
            translated_revision: Some(1),
            translation_pending: Some(false),
            source_language: Some("ja".into()),
            target_language: Some("zh-CN".into()),
            started_at: None,
            first_text_ms: None,
            first_chinese_ms: None,
            recognition_ms: None,
            translation_ms: None,
            queue_ms: None,
        };
        rec.append_subtitle(&sub).unwrap();

        let listed = list_recordings(&root);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].entries.len(), 1);
        assert_eq!(listed[0].entries[0].source, "こんにちは");
        assert_eq!(listed[0].entries[0].target, "你好");

        let md = fs::read_to_string(&listed[0].markdown_path).unwrap();
        assert!(md.contains("原文**：こんにちは"));
        assert!(md.contains("译文**：你好"));

        let _ = fs::remove_dir_all(root);
    }
}
