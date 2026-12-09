use serde::{Deserialize, Serialize};

pub const SOURCE_LANGUAGES: &[(&str, &str)] = &[
    ("auto", "自动检测"),
    ("ja", "日语"),
    ("en", "英语"),
    ("zh", "中文"),
    ("ko", "韩语"),
    ("es", "西班牙语"),
    ("fr", "法语"),
    ("de", "德语"),
    ("ru", "俄语"),
    ("pt", "葡萄牙语"),
    ("it", "意大利语"),
    ("ar", "阿拉伯语"),
    ("hi", "印地语"),
];

pub const TARGET_LANGUAGES: &[(&str, &str)] = &[
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
    ("ja", "日本語"),
    ("en", "English"),
    ("ko", "한국어"),
    ("es", "Español"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("ru", "Русский"),
    ("pt", "Português"),
    ("it", "Italiano"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
];

pub fn source_language_label(code: &str) -> Option<&'static str> {
    SOURCE_LANGUAGES.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

pub fn target_language_label(code: &str) -> Option<&'static str> {
    TARGET_LANGUAGES.iter().find(|(k, _)| *k == code).map(|(_, v)| *v)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Languages {
    pub source: String,
    pub target: String,
}

impl Default for Languages {
    fn default() -> Self {
        Self {
            source: "ja".to_string(),
            target: "zh-CN".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OllamaConfig {
    pub base_url: String,
    pub model: String,
    pub timeout_ms: u64,
    pub keep_alive: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompatibleConfig {
    pub base_url: String,
    pub model: String,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSettings {
    pub provider: String,
    pub ollama: OllamaConfig,
    pub compatible: CompatibleConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceState {
    pub provider: String,
    pub ollama: OllamaConfig,
    pub compatible: CompatibleConfig,
    pub has_key: bool,
    pub local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceUpdate {
    pub provider: String,
    pub ollama: OllamaConfig,
    pub compatible: CompatibleConfig,
    pub api_key: Option<String>,
    pub clear_key: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioApp {
    pub pid: u32,
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
}

fn default_true() -> bool {
    true
}

fn default_source_color() -> String {
    "#dbe3ee".to_string()
}

fn default_target_color() -> String {
    "#f8fafc".to_string()
}

fn default_max_lines() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub device: String,
    pub font_size: u32,
    pub opacity: f64,
    pub width: u32,
    pub bilingual: bool,
    pub overlay_visible: bool,
    pub edit_mode: bool,
    pub live_subtitles: bool,
    #[serde(default = "default_true")]
    pub auto_record: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_source_color")]
    pub source_color: String,
    #[serde(default = "default_target_color")]
    pub target_color: String,
    #[serde(default = "default_max_lines")]
    pub max_lines: u32,
    pub theme: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Bounds>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            device: "cuda".to_string(),
            font_size: 28,
            opacity: 0.68,
            width: 1000,
            bilingual: true,
            overlay_visible: true,
            edit_mode: false,
            live_subtitles: true,
            auto_record: true,
            locked: false,
            source_color: default_source_color(),
            target_color: default_target_color(),
            max_lines: default_max_lines(),
            theme: "system".to_string(),
            bounds: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub device: Option<String>,
    pub font_size: Option<f64>,
    pub opacity: Option<f64>,
    pub width: Option<f64>,
    pub bilingual: Option<bool>,
    pub overlay_visible: Option<bool>,
    pub edit_mode: Option<bool>,
    pub live_subtitles: Option<bool>,
    pub auto_record: Option<bool>,
    pub locked: Option<bool>,
    pub source_color: Option<String>,
    pub target_color: Option<String>,
    pub max_lines: Option<f64>,
    pub theme: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Subtitle {
    pub session: String,
    pub id: u64,
    pub japanese: String,
    pub chinese: String,
    pub ended_at: i64,
    pub latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_final: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translated_revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_pending: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_text_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_chinese_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recognition_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    pub session: String,
    pub id: u64,
    pub japanese: String,
    pub ended_at: i64,
    pub revision: Option<u64>,
    pub is_final: Option<bool>,
    pub started_at: Option<i64>,
    pub first_text_ms: Option<u64>,
    pub recognition_ms: Option<u64>,
    pub queue_ms: Option<u64>,
    pub source_language: Option<String>,
    pub target_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SetupProgress {
    pub stage: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadState {
    pub stage: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub busy: bool,
    pub prepared: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub current_version: String,
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prerelease: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocalSetupState {
    pub status: String,
    pub busy: bool,
    pub eligible: bool,
    pub has_runtime: bool,
    pub has_model: bool,
    pub stage: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub count: u64,
    pub p50: u64,
    pub p95: u64,
    pub dropped: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_text_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_chinese_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recognition_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OverlayRegion {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecordingEntry {
    pub id: u64,
    pub time: String,
    pub ended_at: i64,
    #[serde(default)]
    pub offset_ms: u64,
    pub source_language: String,
    pub target_language: String,
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecordingSessionRecord {
    pub id: String,
    pub folder_name: String,
    pub dir_path: String,
    pub app_name: String,
    pub started_at: String,
    #[serde(default)]
    pub started_at_ms: i64,
    pub source_lang: String,
    pub target_lang: String,
    pub audio_path: String,
    pub markdown_path: String,
    pub has_audio: bool,
    pub entries: Vec<RecordingEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub settings: Settings,
    pub running: bool,
    pub session: Option<String>,
    pub selected_app: Option<AudioApp>,
    pub status: String,
    pub level: f64,
    pub subtitle: Option<Subtitle>,
    pub history: Vec<Subtitle>,
    pub setup: SetupProgress,
    pub ready: bool,
    pub gpu_checked: bool,
    pub device_checked: Option<String>,
    pub warning: Option<String>,
    pub config_path: String,
    pub model_path: String,
    pub recordings_dir: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_recording_path: Option<String>,
    pub ollama_url: String,
    pub ollama_model: String,
    pub download: DownloadState,
    pub update: UpdateState,
    pub local_setup: LocalSetupState,
    pub languages: Languages,
    pub service: ServiceState,
    pub glossary: Vec<GlossaryTerm>,
    pub resolved_theme: String,
    pub metrics: Metrics,
}
