pub mod config;
pub mod local_setup;
pub mod model_files;
pub mod ollama;
pub mod ollama_setup_runtime;
pub mod pipeline;
pub mod recordings;
pub mod secrets;
pub mod setup_download;
pub mod subtitles;
pub mod types;
pub mod updates;
pub mod worker_client;

use crate::config::{
    is_local_url, model_directory, parse_config, parse_languages, read_config, sanitize_glossary,
    save_json, Config, INDEX_MODEL, LOCAL_OLLAMA_URL,
};
use crate::local_setup::{default_local_configuration, initial_local_setup, LocalSetupManager};
use crate::model_files::model_prepared;
use crate::ollama::check_ollama;
use crate::pipeline::{percentile, TranslationQueue};
use crate::recordings::{
    delete_recording as remove_recording_dir, export_recording_srt as write_recording_srt,
    list_recordings as scan_recordings, read_recording_audio_bytes, ActiveRecorder,
};
use crate::secrets::SecretStore;
use crate::subtitles::{receive_transcript, receive_translation};
use crate::types::{
    AppState, AudioApp, Bounds, DownloadState, GlossaryTerm, Languages, Metrics, OverlayRegion,
    RecordingSessionRecord, ServiceState, ServiceUpdate, Settings, SettingsPatch, SetupProgress,
    Transcript, UpdateState,
};
use crate::updates::{check_github_updates, trusted_project_url};
use crate::worker_client::WorkerClient;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[cfg(windows)]
fn get_cursor_pos() -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut pt) } != 0 {
        Some((pt.x, pt.y))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn get_cursor_pos() -> Option<(i32, i32)> {
    None
}

fn system_is_dark() -> bool {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::System::Registry::{
            RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
        };
        let subkey: Vec<u16> = OsStr::new(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        )
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
        let value: Vec<u16> = OsStr::new("AppsUseLightTheme")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut core::ffi::c_void,
                &mut size,
            )
        };
        if status == 0 {
            return data == 0;
        }
        true
    }
    #[cfg(not(windows))]
    {
        true
    }
}

fn resolve_theme(theme: &str) -> String {
    match theme {
        "light" => "light".to_string(),
        "dark" => "dark".to_string(),
        _ => {
            if system_is_dark() {
                "dark".to_string()
            } else {
                "light".to_string()
            }
        }
    }
}

struct DragState {
    cursor_x: i32,
    cursor_y: i32,
    win_x: i32,
    win_y: i32,
}

struct SharedBackend {
    app: AppHandle,
    config_path: PathBuf,
    settings_path: PathBuf,
    user_data_dir: PathBuf,
    recordings_dir: PathBuf,
    resources_dir: PathBuf,
    dev_root: Option<PathBuf>,
    secrets: SecretStore,
    config: Mutex<Config>,
    state: Mutex<AppState>,
    recorder: Mutex<Option<ActiveRecorder>>,
    sample_latencies: Mutex<Vec<u64>>,
    overlay_regions: Mutex<Vec<OverlayRegion>>,
    drag: Mutex<Option<DragState>>,
    download_target: Mutex<Option<PathBuf>>,
    worker: tokio::sync::Mutex<Option<Arc<WorkerClient>>>,
    translation: Mutex<Option<TranslationQueue>>,
    local_setup: Arc<LocalSetupManager>,
}

impl SharedBackend {
    fn broadcast(&self) {
        let snapshot = self.state.lock().unwrap().clone();
        let _ = self.app.emit("state:changed", &snapshot);
    }

    fn persist_settings(&self) {
        let settings = self.state.lock().unwrap().settings.clone();
        if save_json(&self.settings_path, &settings).is_err() {
            self.state.lock().unwrap().warning = Some("设置保存失败，请检查磁盘权限".to_string());
        }
    }

    fn capture_executable(&self) -> PathBuf {
        self.resources_dir.join("native").join("loopback.exe")
    }

    fn translation_key(&self) -> String {
        let cfg = self.config.lock().unwrap().clone();
        if cfg.translation.provider == "compatible" {
            self.secrets.get(&cfg.translation.compatible.base_url)
        } else {
            String::new()
        }
    }

    fn update_config_state(&self) {
        let cfg = self.config.lock().unwrap().clone();
        let mpath = model_directory(&self.config_path, &cfg);
        let prepared = model_prepared(&mpath);
        let has_key = !self.secrets.get(&cfg.translation.compatible.base_url).is_empty();
        let local = if cfg.translation.provider == "compatible" {
            is_local_url(&cfg.translation.compatible.base_url)
        } else {
            is_local_url(&cfg.ollama.base_url)
        };

        let mut st = self.state.lock().unwrap();
        st.model_path = mpath.to_string_lossy().to_string();
        st.ollama_url = cfg.ollama.base_url.clone();
        st.ollama_model = cfg.ollama.model.clone();
        st.languages = cfg.languages.clone();
        st.glossary = cfg.glossary.clone();
        st.service = ServiceState {
            provider: cfg.translation.provider.clone(),
            ollama: cfg.ollama.clone(),
            compatible: cfg.translation.compatible.clone(),
            has_key,
            local,
        };
        if !st.download.busy {
            st.download = DownloadState {
                busy: false,
                prepared,
                stage: if prepared { "complete" } else { "idle" }.into(),
                label: if prepared {
                    "识别模型文件已准备，检查连接后可使用"
                } else {
                    "点击下载识别模型，无需填写路径"
                }
                .into(),
                percent: None,
                error: None,
            };
        }
    }

    fn apply_overlay(&self, reset: bool) {
        let Some(overlay) = self.app.get_webview_window("overlay") else {
            return;
        };
        let (width_cfg, font_size, visible, saved_bounds) = {
            let mut st = self.state.lock().unwrap();
            if reset {
                st.settings.bounds = None;
            }
            (
                st.settings.width,
                st.settings.font_size,
                st.settings.overlay_visible,
                st.settings.bounds,
            )
        };

        let scale = overlay.scale_factor().unwrap_or(1.0);
        let (work_x, work_y, work_w, work_h) = overlay
            .primary_monitor()
            .ok()
            .flatten()
            .map(|m| {
                let pos = m.position();
                let sz = m.size();
                (pos.x, pos.y, sz.width as i32, sz.height as i32)
            })
            .unwrap_or((0, 0, 1920, 1080));

        let phys_w = ((width_cfg as f64) * scale).round() as i32;
        let clamped_w = phys_w.min((work_w - (32.0 * scale) as i32).max(400));
        let phys_h = (((font_size as f64 * 5.5).max(180.0)) * scale).round() as i32;

        let (x, y) = if let Some(b) = saved_bounds {
            (
                b.x.clamp(work_x, (work_x + work_w - clamped_w).max(work_x)),
                b.y.clamp(work_y, (work_y + work_h - phys_h).max(work_y)),
            )
        } else {
            (
                work_x + (work_w - clamped_w) / 2,
                work_y + work_h - phys_h - (88.0 * scale) as i32,
            )
        };

        let _ = overlay.set_size(PhysicalSize::new(clamped_w as u32, phys_h as u32));
        let _ = overlay.set_position(PhysicalPosition::new(x, y));
        let _ = overlay.set_always_on_top(true);
        let _ = overlay.set_focusable(false);
        if visible {
            let _ = overlay.show();
        } else {
            let _ = overlay.hide();
        }
    }

    async fn stop_capture(&self, message: &str) {
        let old_session = {
            let mut st = self.state.lock().unwrap();
            let s = st.session.take();
            st.running = false;
            st.level = 0.0;
            st.subtitle = None;
            st.current_recording_path = None;
            st.status = message.to_string();
            s
        };
        if let Some(rec) = self.recorder.lock().unwrap().take() {
            let _ = rec.flush();
        }
        let tq = self.translation.lock().unwrap().clone();
        if let Some(tq) = tq {
            tq.reset(None).await;
        }
        if old_session.is_some() {
            let w = self.worker.lock().await.clone();
            if let Some(w) = w {
                let _ = w.send(json!({ "action": "stop" })).await;
            }
        }
        self.broadcast();
    }

    async fn dispose_worker(&self) {
        let taken = self.worker.lock().await.take();
        if let Some(w) = taken {
            w.dispose().await;
        }
    }

    async fn get_or_spawn_worker(
        self: &Arc<Self>,
        model_path: &Path,
        downloading: bool,
    ) -> Result<Arc<WorkerClient>, String> {
        {
            if let Some(w) = self.worker.lock().await.clone() {
                return Ok(w);
            }
        }
        let (executable, args) = if let Some(ref root) = self.dev_root {
            let py = root.join(".venv").join("Scripts").join("python.exe");
            if !py.exists() {
                return Err("缺少识别运行组件，请先准备 Python 工作进程".to_string());
            }
            (
                py,
                vec![
                    root.join("python").join("worker.py").to_string_lossy().to_string(),
                    "--model-dir".into(),
                    model_path.to_string_lossy().to_string(),
                    "--capture".into(),
                    self.capture_executable().to_string_lossy().to_string(),
                    "--host-pid".into(),
                    std::process::id().to_string(),
                ],
            )
        } else {
            let exe = self.resources_dir.join("worker").join("kotoba-worker.exe");
            if !exe.exists() {
                return Err("缺少识别运行组件，请检查安装包文件是否完整".to_string());
            }
            (
                exe,
                vec![
                    "--model-dir".into(),
                    model_path.to_string_lossy().to_string(),
                    "--capture".into(),
                    self.capture_executable().to_string_lossy().to_string(),
                    "--host-pid".into(),
                    std::process::id().to_string(),
                ],
            )
        };

        let gpu_path = {
            let cfg = self.config.lock().unwrap().clone();
            if !cfg.asr.gpu_library_path.is_empty() {
                self.config_path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(&cfg.asr.gpu_library_path)
            } else {
                self.resources_dir.join("gpu")
            }
        };

        let mut env: HashMap<String, String> = std::env::vars().collect();
        env.insert("KOTOBA_GPU_PATH".into(), gpu_path.to_string_lossy().to_string());
        env.insert("PYTHONUTF8".into(), "1".into());

        let me_ev = Arc::clone(self);
        let me_crash = Arc::clone(self);
        let client = Arc::new(WorkerClient::new(
            executable,
            args,
            env,
            move |msg| {
                let b = Arc::clone(&me_ev);
                tauri::async_runtime::spawn(async move {
                    if downloading {
                        b.handle_download_msg(msg).await;
                    } else {
                        b.handle_worker_msg(msg).await;
                    }
                });
            },
            move |err_msg| {
                let b = Arc::clone(&me_crash);
                tauri::async_runtime::spawn(async move {
                    *b.worker.lock().await = None;
                    if downloading {
                        b.fail_download("下载组件退出，请重试；已下载的缓存会保留".to_string())
                            .await;
                        return;
                    }
                    {
                        let mut st = b.state.lock().unwrap();
                        st.ready = false;
                        st.device_checked = None;
                        st.setup = SetupProgress {
                            stage: "error".into(),
                            label: "识别组件退出".into(),
                            percent: None,
                            error: Some(err_msg.clone()),
                            busy: false,
                        };
                    }
                    b.stop_capture(&err_msg).await;
                });
            },
        ));

        *self.worker.lock().await = Some(client.clone());
        Ok(client)
    }

    async fn fail_download(&self, message: String) {
        {
            let mut st = self.state.lock().unwrap();
            st.download = DownloadState {
                busy: false,
                prepared: false,
                stage: "error".into(),
                label: "识别模型下载失败，可重试".into(),
                percent: None,
                error: Some(message),
            };
        }
        self.dispose_worker().await;
        self.broadcast();
    }

    async fn handle_download_msg(self: &Arc<Self>, msg: Value) {
        if !self.state.lock().unwrap().download.busy {
            return;
        }
        let kind = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "progress" => {
                let label = msg
                    .get("label")
                    .and_then(|v| v.as_str())
                    .unwrap_or("正在下载识别模型…")
                    .to_string();
                let percent = msg.get("percent").and_then(|v| v.as_u64()).map(|p| p.min(100));
                {
                    let mut st = self.state.lock().unwrap();
                    st.download = DownloadState {
                        busy: true,
                        prepared: false,
                        stage: "download".into(),
                        label,
                        percent,
                        error: None,
                    };
                }
                self.broadcast();
            }
            "download_error" | "error" => {
                let text = msg
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("识别模型下载失败")
                    .to_string();
                self.fail_download(text).await;
            }
            "download_complete" => {
                let target = self.download_target.lock().unwrap().clone();
                let Some(target_dir) = target else {
                    self.fail_download("下载目标目录无效".into()).await;
                    return;
                };
                if !model_prepared(&target_dir) {
                    self.fail_download("下载完成但识别模型文件不完整，请重试".into())
                        .await;
                    return;
                }
                if let Ok(mut latest) = read_config(&self.config_path) {
                    if !model_prepared(&model_directory(&self.config_path, &latest)) {
                        latest.asr.model_path = target_dir.to_string_lossy().to_string();
                    }
                    let _ = save_json(&self.config_path, &latest);
                    *self.config.lock().unwrap() = latest;
                    self.update_config_state();
                }
                {
                    let mut st = self.state.lock().unwrap();
                    st.download = DownloadState {
                        busy: false,
                        prepared: true,
                        stage: "complete".into(),
                        label: "识别模型已下载；正在检查翻译服务和推理设备".into(),
                        percent: None,
                        error: None,
                    };
                }
                self.dispose_worker().await;
                self.broadcast();
                let b = Arc::clone(self);
                tauri::async_runtime::spawn(async move {
                    let _ = b.check_configuration().await;
                });
            }
            _ => {}
        }
    }

    async fn handle_worker_msg(self: &Arc<Self>, msg: Value) {
        let kind = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(sess) = msg.get("session").and_then(|v| v.as_str()) {
            let active_sess = self.state.lock().unwrap().session.clone();
            if active_sess.as_deref() != Some(sess) {
                return;
            }
        }
        match kind {
            "progress" => {
                let mut st = self.state.lock().unwrap();
                st.setup = SetupProgress {
                    busy: true,
                    stage: msg.get("stage").and_then(|v| v.as_str()).unwrap_or("check").into(),
                    label: msg.get("label").and_then(|v| v.as_str()).unwrap_or("检查中…").into(),
                    percent: msg.get("percent").and_then(|v| v.as_u64()),
                    error: None,
                };
                drop(st);
                self.broadcast();
            }
            "ready" => {
                let dev = msg.get("device").and_then(|v| v.as_str()).unwrap_or("cpu");
                {
                    let mut st = self.state.lock().unwrap();
                    st.ready = true;
                    st.device_checked = Some(dev.to_string());
                    st.gpu_checked = dev == "cuda";
                    st.setup = SetupProgress {
                        busy: false,
                        stage: "ready".into(),
                        label: format!("{} 推理自检通过", if dev == "cuda" { "GPU" } else { "CPU" }),
                        percent: None,
                        error: None,
                    };
                    st.warning = None;
                    st.status = "本地模型已就绪，选择应用开始监听".into();
                }
                self.broadcast();
            }
            "level" => {
                if let Some(val) = msg.get("value").and_then(|v| v.as_f64()) {
                    self.state.lock().unwrap().level = val.clamp(0.0, 1.0);
                    self.broadcast();
                }
            }
            "status" => {
                if let Some(text) = msg.get("message").and_then(|v| v.as_str()) {
                    self.state.lock().unwrap().status = text.to_string();
                    self.broadcast();
                }
            }
            "transcript" => {
                let target_lang = self.config.lock().unwrap().languages.target.clone();
                let to_i64 = |v: Option<&Value>| -> Option<i64> {
                    v.and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64)))
                };
                let to_u64 = |v: Option<&Value>| -> Option<u64> {
                    v.and_then(|x| {
                        x.as_u64()
                            .or_else(|| x.as_f64().map(|f| f.max(0.0).round() as u64))
                    })
                };
                let item = Transcript {
                    session: msg.get("session").and_then(|v| v.as_str()).unwrap_or("").into(),
                    id: to_u64(msg.get("id")).unwrap_or(0),
                    japanese: msg
                        .get("japanese")
                        .or_else(|| msg.get("text"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .into(),
                    ended_at: to_i64(msg.get("endedAt"))
                        .unwrap_or_else(|| chrono::Utc::now().timestamp_millis()),
                    revision: to_u64(msg.get("revision")),
                    is_final: msg.get("isFinal").and_then(|v| v.as_bool()),
                    started_at: to_i64(msg.get("startedAt")),
                    first_text_ms: to_u64(msg.get("firstTextMs")),
                    recognition_ms: to_u64(msg.get("recognitionMs")),
                    queue_ms: to_u64(msg.get("queueMs")),
                    source_language: msg
                        .get("sourceLanguage")
                        .or_else(|| msg.get("language"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    target_language: Some(target_lang),
                };
                {
                    let mut st = self.state.lock().unwrap();
                    let next = receive_transcript(st.subtitle.as_ref(), item.clone());
                    st.metrics.first_text_ms = next.first_text_ms;
                    st.metrics.recognition_ms = next.recognition_ms;
                    st.metrics.queue_ms = next.queue_ms;
                    st.subtitle = Some(next);
                }
                self.broadcast();
                let tq = self.translation.lock().unwrap().clone();
                if let Some(tq) = tq {
                    let me = Arc::clone(self);
                    tq.add(item, move || {
                        {
                            let mut st = me.state.lock().unwrap();
                            st.metrics.dropped += 1;
                            st.warning = Some("处理速度低于播放速度，已跳过较旧的待处理语句".into());
                        }
                        me.broadcast();
                    })
                    .await;
                }
            }
            "dropped" => {
                {
                    let mut st = self.state.lock().unwrap();
                    st.metrics.dropped += 1;
                    st.warning = Some("处理速度低于播放速度，已跳过较旧的待处理语句".into());
                }
                self.broadcast();
            }
            "device_error" => {
                let text = msg
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("计算设备初始化失败")
                    .to_string();
                {
                    let mut st = self.state.lock().unwrap();
                    st.ready = false;
                    st.device_checked = None;
                    st.gpu_checked = false;
                    st.setup = SetupProgress {
                        busy: false,
                        stage: "error".into(),
                        label: "计算设备检查未通过".into(),
                        percent: None,
                        error: Some(text),
                    };
                }
                self.broadcast();
            }
            "capture_ended" => {
                let text = msg
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("音频采集已结束，请重新选择应用")
                    .to_string();
                self.stop_capture(&text).await;
            }
            "error" | "capture_error" | "recognition_error" => {
                let text = msg
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("识别组件发生错误")
                    .to_string();
                let was_running = self.state.lock().unwrap().running;
                {
                    let mut st = self.state.lock().unwrap();
                    if !was_running {
                        st.ready = false;
                        st.device_checked = None;
                        st.setup = SetupProgress {
                            busy: false,
                            stage: "error".into(),
                            label: "检查未通过".into(),
                            percent: None,
                            error: Some(text.clone()),
                        };
                    } else {
                        st.warning = Some(text.clone());
                    }
                }
                if was_running {
                    self.stop_capture(&text).await;
                } else {
                    self.broadcast();
                }
            }
            _ => {}
        }
    }

    fn check_configuration<'a>(
        self: &'a Arc<Self>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>> {
        Box::pin(async move {
        {
            let st = self.state.lock().unwrap();
            if st.setup.busy || st.download.busy || st.local_setup.busy {
                return Err("正在检查或下载中，请稍候".to_string());
            }
        }
        let cfg = read_config(&self.config_path)?;
        *self.config.lock().unwrap() = cfg.clone();
        self.update_config_state();

        {
            let mut st = self.state.lock().unwrap();
            st.ready = false;
            st.device_checked = None;
            st.setup = SetupProgress {
                busy: true,
                stage: "check".into(),
                label: "正在检查翻译服务与识别模型…".into(),
                percent: None,
                error: None,
            };
        }
        self.broadcast();

        let mpath = model_directory(&self.config_path, &cfg);
        if !model_prepared(&mpath) {
            let mut st = self.state.lock().unwrap();
            st.setup = SetupProgress {
                busy: false,
                stage: "error".into(),
                label: "缺少识别模型".into(),
                percent: None,
                error: Some("尚未准备 Whisper 识别模型，请先点击「一键下载识别模型」".into()),
            };
            drop(st);
            self.broadcast();
            return Ok(());
        }

        if cfg.translation.provider == "ollama" {
            if let Err(e) = check_ollama(&cfg).await {
                let mut st = self.state.lock().unwrap();
                st.setup = SetupProgress {
                    busy: false,
                    stage: "error".into(),
                    label: "翻译服务未就绪".into(),
                    percent: None,
                    error: Some(e),
                };
                drop(st);
                self.broadcast();
                return Ok(());
            }
        }

        let device = self.state.lock().unwrap().settings.device.clone();
        match self.get_or_spawn_worker(&mpath, false).await {
            Ok(w) => {
                if let Err(e) = w.send(json!({ "action": "check", "device": device })).await {
                    let mut st = self.state.lock().unwrap();
                    st.setup = SetupProgress {
                        busy: false,
                        stage: "error".into(),
                        label: "识别组件通信失败".into(),
                        percent: None,
                        error: Some(e),
                    };
                    drop(st);
                    self.broadcast();
                }
            }
            Err(e) => {
                let mut st = self.state.lock().unwrap();
                st.setup = SetupProgress {
                    busy: false,
                    stage: "error".into(),
                    label: "识别组件启动失败".into(),
                    percent: None,
                    error: Some(e),
                };
                drop(st);
                self.broadcast();
            }
        }
        Ok(())
        })
    }

    async fn list_apps(&self) -> Result<Vec<AudioApp>, String> {
        let exe = self.capture_executable();
        if !exe.exists() {
            return Err("找不到音频采集组件，请先运行 npm run build:native".to_string());
        }
        let mut cmd = Command::new(&exe);
        cmd.arg("--list").stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = tokio::time::timeout(std::time::Duration::from_secs(8), cmd.output())
            .await
            .map_err(|_| "获取音频应用列表超时".to_string())?
            .map_err(|e| format!("无法执行音频采集组件：{e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut apps: Vec<AudioApp> =
            serde_json::from_str(&text).map_err(|e| format!("解析音频应用列表失败：{e}"))?;
        let my_pid = std::process::id();
        apps.retain(|a| a.pid != my_pid && a.pid > 0);
        apps.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.cmp(&b.name)));
        Ok(apps)
    }

    async fn start_capture(self: &Arc<Self>, candidate: AudioApp) -> Result<(), String> {
        {
            let st = self.state.lock().unwrap();
            if !st.ready || st.setup.busy || st.download.busy || st.local_setup.busy {
                return Err("请先检查连接并完成识别模型自检".to_string());
            }
        }
        let apps = self.list_apps().await?;
        let selected = apps
            .into_iter()
            .find(|a| a.pid == candidate.pid)
            .ok_or_else(|| "应用已退出或尚未创建音频会话，请播放声音后刷新".to_string())?;

        self.stop_capture("已暂停监听").await;

        let session_id = uuid::Uuid::new_v4().to_string();
        let (device, streaming, auto_record, lang, target_lang, mpath) = {
            let mut st = self.state.lock().unwrap();
            st.session = Some(session_id.clone());
            st.running = true;
            st.selected_app = Some(selected.clone());
            st.warning = None;
            st.subtitle = None;
            st.history.clear();
            st.metrics = Metrics::default();
            st.status = "正在启动应用音频采集".into();
            let cfg = self.config.lock().unwrap().clone();
            (
                st.settings.device.clone(),
                st.settings.live_subtitles,
                st.settings.auto_record,
                cfg.languages.source.clone(),
                cfg.languages.target.clone(),
                model_directory(&self.config_path, &cfg),
            )
        };

        let mut record_audio_path: Option<String> = None;
        if auto_record {
            match ActiveRecorder::start(&self.recordings_dir, &selected.name, &lang, &target_lang) {
                Ok((rec, audio_path)) => {
                    self.state.lock().unwrap().current_recording_path =
                        Some(rec.dir_path().to_string());
                    *self.recorder.lock().unwrap() = Some(rec);
                    record_audio_path = Some(audio_path.to_string_lossy().to_string());
                }
                Err(e) => {
                    self.state.lock().unwrap().warning = Some(format!("自动记录初始化失败：{e}"));
                }
            }
        }

        self.sample_latencies.lock().unwrap().clear();
        let tq = self.translation.lock().unwrap().clone();
        if let Some(tq) = tq {
            tq.reset(Some(session_id.clone())).await;
        }

        let w = self.get_or_spawn_worker(&mpath, false).await?;
        if let Err(e) = w
            .send(json!({
                "action": "start",
                "session": session_id,
                "pid": selected.pid,
                "device": device,
                "streaming": streaming,
                "language": lang,
                "recordAudioPath": record_audio_path,
            }))
            .await
        {
            self.stop_capture("启动监听失败").await;
            return Err(e);
        }
        self.broadcast();
        Ok(())
    }
}

// ==================== TAURI COMMANDS ====================

#[tauri::command]
fn get_state(backend: State<'_, Arc<SharedBackend>>) -> AppState {
    backend.state.lock().unwrap().clone()
}

#[tauri::command]
async fn list_apps(backend: State<'_, Arc<SharedBackend>>) -> Result<Vec<AudioApp>, String> {
    backend.list_apps().await
}

#[tauri::command]
async fn start_capture(
    backend: State<'_, Arc<SharedBackend>>,
    app: AudioApp,
) -> Result<(), String> {
    backend.start_capture(app).await
}

#[tauri::command]
async fn stop_capture(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    backend.stop_capture("已暂停监听").await;
    Ok(())
}

#[tauri::command]
async fn check_device(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    backend.check_configuration().await
}

#[tauri::command]
fn open_config(app: AppHandle, backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    app.opener()
        .open_path(backend.config_path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_models(app: AppHandle, backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    let dir = backend.state.lock().unwrap().model_path.clone();
    let _ = std::fs::create_dir_all(&dir);
    app.opener()
        .open_path(dir, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_settings(
    backend: State<'_, Arc<SharedBackend>>,
    patch: SettingsPatch,
) -> Result<(), String> {
    let mut device_changed = false;
    {
        let mut st = backend.state.lock().unwrap();
        if let Some(live) = patch.live_subtitles {
            if live != st.settings.live_subtitles && st.running {
                return Err("请先暂停监听，再切换字幕模式".to_string());
            }
            st.settings.live_subtitles = live;
        }
        if let Some(auto_rec) = patch.auto_record {
            if auto_rec != st.settings.auto_record && st.running {
                return Err("请先暂停监听，再切换自动记录开关".to_string());
            }
            st.settings.auto_record = auto_rec;
        }
        if let Some(locked) = patch.locked {
            st.settings.locked = locked;
            if locked {
                st.settings.edit_mode = false;
            }
        }
        if let Some(ref c) = patch.source_color {
            if c.starts_with('#') && (c.len() == 4 || c.len() == 7) {
                st.settings.source_color = c.clone();
            }
        }
        if let Some(ref c) = patch.target_color {
            if c.starts_with('#') && (c.len() == 4 || c.len() == 7) {
                st.settings.target_color = c.clone();
            }
        }
        if let Some(ml) = patch.max_lines {
            if ml.is_finite() {
                st.settings.max_lines = ml.round().clamp(1.0, 3.0) as u32;
            }
        }
        if let Some(fs) = patch.font_size {
            if !fs.is_finite() {
                return Err("字幕设置必须是有效数值".into());
            }
            st.settings.font_size = fs.round().clamp(16.0, 52.0) as u32;
        }
        if let Some(op) = patch.opacity {
            if !op.is_finite() {
                return Err("字幕设置必须是有效数值".into());
            }
            st.settings.opacity = op.clamp(0.0, 1.0);
        }
        if let Some(w) = patch.width {
            if !w.is_finite() {
                return Err("字幕设置必须是有效数值".into());
            }
            st.settings.width = w.round().clamp(400.0, 2000.0) as u32;
        }
        if let Some(v) = patch.bilingual {
            st.settings.bilingual = v;
        }
        if let Some(v) = patch.overlay_visible {
            st.settings.overlay_visible = v;
        }
        if let Some(v) = patch.edit_mode {
            st.settings.edit_mode = v;
        }
        if let Some(theme) = patch.theme {
            if !matches!(theme.as_str(), "system" | "light" | "dark") {
                return Err("无效主题".into());
            }
            st.resolved_theme = resolve_theme(&theme);
            st.settings.theme = theme;
        }
        if let Some(dev) = patch.device {
            if dev != st.settings.device {
                if !matches!(dev.as_str(), "cuda" | "cpu") {
                    return Err("无效设备".into());
                }
                if st.setup.busy || st.download.busy || st.local_setup.busy {
                    return Err("正在下载或检查中，请稍后再切换设备".into());
                }
                let mut latest = read_config(&backend.config_path)?;
                latest.asr.device = dev.clone();
                save_json(&backend.config_path, &latest)?;
                *backend.config.lock().unwrap() = latest;
                st.settings.device = dev;
                st.ready = false;
                st.device_checked = None;
                st.gpu_checked = false;
                st.setup = SetupProgress {
                    busy: false,
                    stage: "idle".into(),
                    label: "计算设备已切换，请重新检查连接".into(),
                    percent: None,
                    error: None,
                };
                device_changed = true;
            }
        }
    }
    if device_changed {
        backend.update_config_state();
        backend.stop_capture("计算设备已切换，请重新检查连接").await;
        backend.dispose_worker().await;
    }
    backend.persist_settings();
    backend.apply_overlay(false);
    backend.broadcast();
    Ok(())
}

#[tauri::command]
fn reset_position(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    backend.apply_overlay(true);
    backend.persist_settings();
    backend.broadcast();
    Ok(())
}

#[tauri::command]
async fn download_model(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    {
        let st = backend.state.lock().unwrap();
        if st.download.busy || st.setup.busy || st.running || st.local_setup.busy {
            return Err("请先暂停监听，并等待当前下载或检查完成".into());
        }
    }
    let cfg = read_config(&backend.config_path)?;
    *backend.config.lock().unwrap() = cfg.clone();
    backend.update_config_state();

    let existing = model_directory(&backend.config_path, &cfg);
    if model_prepared(&existing) {
        {
            let mut st = backend.state.lock().unwrap();
            st.download = DownloadState {
                busy: false,
                prepared: true,
                stage: "complete".into(),
                label: "已找到现有识别模型，跳过下载".into(),
                percent: None,
                error: None,
            };
        }
        backend.broadcast();
        return backend.check_configuration().await;
    }

    let target = backend.user_data_dir.join("models").join("whisper-large-v3-turbo");
    std::fs::create_dir_all(&target).map_err(|e| format!("创建模型目录失败：{e}"))?;
    *backend.download_target.lock().unwrap() = Some(target.clone());
    {
        let mut st = backend.state.lock().unwrap();
        st.download = DownloadState {
            busy: true,
            prepared: false,
            stage: "download".into(),
            label: "正在启动下载组件，约需 1.6 GB 空间".into(),
            percent: None,
            error: None,
        };
        st.ready = false;
        st.device_checked = None;
    }
    backend.dispose_worker().await;
    backend.broadcast();

    match backend.get_or_spawn_worker(&target, true).await {
        Ok(w) => {
            if let Err(e) = w.send(json!({ "action": "download" })).await {
                backend.fail_download(e).await;
            }
        }
        Err(e) => backend.fail_download(e).await,
    }
    Ok(())
}

#[tauri::command]
async fn save_languages(
    backend: State<'_, Arc<SharedBackend>>,
    languages: Languages,
) -> Result<(), String> {
    {
        let st = backend.state.lock().unwrap();
        if st.setup.busy || st.download.busy || st.local_setup.busy {
            return Err("正在下载或检查中，请稍后再修改语言".into());
        }
    }
    let parsed = parse_languages(&serde_json::to_value(&languages).unwrap())?;
    let mut latest = read_config(&backend.config_path)?;
    latest.languages = parsed;
    save_json(&backend.config_path, &latest)?;
    *backend.config.lock().unwrap() = latest;
    backend.update_config_state();
    if backend.state.lock().unwrap().running {
        backend.stop_capture("语言已更新，请重新开始监听").await;
    } else {
        backend.broadcast();
    }
    Ok(())
}

#[tauri::command]
async fn save_service(
    backend: State<'_, Arc<SharedBackend>>,
    service: ServiceUpdate,
) -> Result<(), String> {
    {
        let st = backend.state.lock().unwrap();
        if st.setup.busy || st.download.busy || st.local_setup.busy {
            return Err("正在下载或检查中，请稍后再保存配置".into());
        }
    }
    let latest = read_config(&backend.config_path)?;
    let candidate = json!({
        "ollama": service.ollama,
        "asr": latest.asr,
        "languages": latest.languages,
        "translation": {
            "provider": service.provider,
            "compatible": service.compatible
        }
    });
    let next = parse_config(&candidate)?;
    if service.clear_key == Some(true) {
        backend.secrets.set(&next.translation.compatible.base_url, "")?;
    } else if let Some(ref key) = service.api_key {
        if !key.trim().is_empty() {
            backend
                .secrets
                .set(&next.translation.compatible.base_url, key.trim())?;
        }
    }
    save_json(&backend.config_path, &next)?;
    *backend.config.lock().unwrap() = next.clone();
    backend.update_config_state();
    {
        let mut st = backend.state.lock().unwrap();
        st.ready = false;
        st.device_checked = None;
        st.setup = SetupProgress {
            busy: false,
            stage: "idle".into(),
            label: "服务配置已保存，请重新检查连接".into(),
            percent: None,
            error: None,
        };
    }
    if backend.state.lock().unwrap().running {
        backend.stop_capture("服务配置已保存，请重新检查连接").await;
    } else {
        backend.broadcast();
    }
    let b = Arc::clone(&backend);
    tauri::async_runtime::spawn(async move {
        b.local_setup.detect(next).await;
    });
    Ok(())
}

#[tauri::command]
fn overlay_regions(
    backend: State<'_, Arc<SharedBackend>>,
    regions: Vec<OverlayRegion>,
) -> Result<(), String> {
    if regions.len() > 2 {
        return Err("Invalid overlay regions".into());
    }
    *backend.overlay_regions.lock().unwrap() = regions;
    Ok(())
}

#[tauri::command]
fn drag_overlay(
    backend: State<'_, Arc<SharedBackend>>,
    phase: String,
) -> Result<(), String> {
    let Some(overlay) = backend.app.get_webview_window("overlay") else {
        return Ok(());
    };
    let Some((cx, cy)) = get_cursor_pos() else {
        return Ok(());
    };
    match phase.as_str() {
        "start" => {
            if let Ok(pos) = overlay.outer_position() {
                *backend.drag.lock().unwrap() = Some(DragState {
                    cursor_x: cx,
                    cursor_y: cy,
                    win_x: pos.x,
                    win_y: pos.y,
                });
            }
        }
        "move" => {
            if let Some(ref d) = *backend.drag.lock().unwrap() {
                let nx = d.win_x + (cx - d.cursor_x);
                let ny = d.win_y + (cy - d.cursor_y);
                let _ = overlay.set_position(PhysicalPosition::new(nx, ny));
            }
        }
        "end" => {
            *backend.drag.lock().unwrap() = None;
            if let Ok(pos) = overlay.outer_position() {
                backend.state.lock().unwrap().settings.bounds = Some(Bounds { x: pos.x, y: pos.y });
                backend.persist_settings();
                backend.broadcast();
            }
        }
        _ => return Err("Invalid drag phase".into()),
    }
    Ok(())
}

#[tauri::command]
async fn check_updates(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    let ver = {
        let mut st = backend.state.lock().unwrap();
        if st.update.status == "checking" {
            return Ok(());
        }
        st.update.status = "checking".into();
        st.update.message = "正在查询 GitHub 发布版本…".into();
        st.update.current_version.clone()
    };
    backend.broadcast();
    let result = check_github_updates(&ver).await;
    backend.state.lock().unwrap().update = result;
    backend.broadcast();
    Ok(())
}

#[tauri::command]
fn open_update(
    app: AppHandle,
    backend: State<'_, Arc<SharedBackend>>,
    target: String,
) -> Result<(), String> {
    let url = {
        let st = backend.state.lock().unwrap();
        if st.update.status != "available" {
            return Err("请先检查更新并选择可用版本".into());
        }
        match target.as_str() {
            "release" => st.update.release_url.clone(),
            "download" => st.update.download_url.clone(),
            _ => return Err("无效更新目标".into()),
        }
    };
    let Some(u) = url else {
        return Err("没有可信的 GitHub 更新地址，请重新检查".into());
    };
    if !trusted_project_url(&u) {
        return Err("没有可信的 GitHub 更新地址，请重新检查".into());
    }
    app.opener().open_url(u, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn detect_local_setup(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    let cfg = read_config(&backend.config_path)?;
    backend.local_setup.detect(cfg).await;
    Ok(())
}

#[tauri::command]
async fn prepare_local_setup(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    {
        let st = backend.state.lock().unwrap();
        if st.running {
            return Err("请先暂停监听，再准备本机环境".into());
        }
        if st.setup.busy || st.download.busy || st.local_setup.busy {
            return Err("当前正在检测或准备中，请稍候".into());
        }
    }
    {
        let mut st = backend.state.lock().unwrap();
        st.ready = false;
        st.device_checked = None;
    }
    backend.broadcast();

    let cfg = read_config(&backend.config_path)?;
    let cfg_path = backend.config_path.clone();
    let b_ref = Arc::clone(&backend);
    backend
        .local_setup
        .prepare(cfg, move || {
            let mut latest = read_config(&cfg_path)?;
            if !default_local_configuration(&latest) {
                return Err(
                    "本机模型已准备，但配置已被更改；未覆盖自定义服务，请重新选择服务后检查"
                        .into(),
                );
            }
            latest.ollama.base_url = LOCAL_OLLAMA_URL.to_string();
            latest.ollama.model = INDEX_MODEL.to_string();
            save_json(&cfg_path, &latest)?;
            *b_ref.config.lock().unwrap() = latest;
            b_ref.update_config_state();
            Ok(())
        })
        .await?;

    let is_ready = backend.state.lock().unwrap().local_setup.status == "ready";
    if is_ready {
        let mpath = PathBuf::from(backend.state.lock().unwrap().model_path.clone());
        if model_prepared(&mpath) {
            let _ = backend.check_configuration().await;
        } else {
            backend.state.lock().unwrap().setup = SetupProgress {
                busy: false,
                stage: "idle".into(),
                label: "翻译环境已自动配置，请点击下载 Whisper 识别模型".into(),
                percent: None,
                error: None,
            };
            backend.broadcast();
        }
    }
    Ok(())
}

#[tauri::command]
async fn cancel_local_setup(backend: State<'_, Arc<SharedBackend>>) -> Result<(), String> {
    backend.local_setup.cancel().await;
    Ok(())
}

#[tauri::command]
fn list_recordings(backend: State<'_, Arc<SharedBackend>>) -> Vec<RecordingSessionRecord> {
    scan_recordings(&backend.recordings_dir)
}

#[tauri::command]
fn delete_recording(backend: State<'_, Arc<SharedBackend>>, id: String) -> Result<(), String> {
    let active = backend.state.lock().unwrap().current_recording_path.clone();
    if let Some(ref cur) = active {
        if cur.ends_with(&id) {
            return Err("无法删除正在录制的当前会话，请先暂停监听".into());
        }
    }
    remove_recording_dir(&backend.recordings_dir, &id)
}

#[tauri::command]
fn export_recording_srt(
    backend: State<'_, Arc<SharedBackend>>,
    id: String,
) -> Result<String, String> {
    write_recording_srt(&backend.recordings_dir, &id)
}

#[tauri::command]
fn read_recording_audio(
    backend: State<'_, Arc<SharedBackend>>,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    let bytes = read_recording_audio_bytes(&backend.recordings_dir, &id)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn save_glossary(
    backend: State<'_, Arc<SharedBackend>>,
    glossary: Vec<GlossaryTerm>,
) -> Result<(), String> {
    let clean = sanitize_glossary(glossary)?;
    let mut latest = read_config(&backend.config_path)?;
    latest.glossary = clean;
    save_json(&backend.config_path, &latest)?;
    *backend.config.lock().unwrap() = latest;
    backend.update_config_state();
    backend.broadcast();
    Ok(())
}

#[tauri::command]
fn open_recording_path(
    app: AppHandle,
    backend: State<'_, Arc<SharedBackend>>,
    path: Option<String>,
) -> Result<(), String> {
    let _ = std::fs::create_dir_all(&backend.recordings_dir);
    let target = match path {
        Some(p) if !p.trim().is_empty() => {
            let candidate = PathBuf::from(&p);
            let root_canon = std::fs::canonicalize(&backend.recordings_dir)
                .unwrap_or_else(|_| backend.recordings_dir.clone());
            let cand_canon = std::fs::canonicalize(&candidate)
                .map_err(|_| "找不到指定的记录文件或目录".to_string())?;
            if !cand_canon.starts_with(&root_canon) {
                return Err("仅允许打开记录目录内的文件".to_string());
            }
            cand_canon
        }
        _ => backend.recordings_dir.clone(),
    };
    app.opener()
        .open_path(target.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

// ==================== APP BOOTSTRAP ====================

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("control") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let user_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let _ = std::fs::create_dir_all(&user_data_dir);
            let recordings_dir = user_data_dir.join("recordings");
            let _ = std::fs::create_dir_all(&recordings_dir);

            let dev_root = if cfg!(debug_assertions) {
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .map(|p| p.to_path_buf())
            } else {
                None
            };

            let resources_dir = if let Some(ref root) = dev_root {
                root.join("build")
            } else {
                app.path()
                    .resource_dir()
                    .unwrap_or_else(|_| user_data_dir.clone())
            };

            let config_path = if let Some(ref root) = dev_root {
                root.join("config.json")
            } else {
                user_data_dir.join("config.json")
            };
            if !config_path.exists() {
                let _ = save_json(&config_path, &Config::default());
            }

            let settings_path = user_data_dir.join("settings.json");
            let mut settings = Settings::default();
            if let Ok(raw) = std::fs::read_to_string(&settings_path) {
                if let Ok(loaded) = serde_json::from_str::<Settings>(&raw) {
                    settings = loaded;
                }
            }

            let mut warning = None;
            let cfg = match read_config(&config_path) {
                Ok(c) => c,
                Err(e) => {
                    warning = Some(e);
                    Config::default()
                }
            };
            settings.device = cfg.asr.device.clone();

            let secrets = SecretStore::new(user_data_dir.join("credentials.bin"));
            let version = app.package_info().version.to_string();
            let resolved_theme = resolve_theme(&settings.theme);

            let initial_state = AppState {
                settings: settings.clone(),
                running: false,
                session: None,
                selected_app: None,
                status: "配置模型后，检查连接即可开始".into(),
                level: 0.0,
                subtitle: None,
                history: Vec::new(),
                setup: SetupProgress {
                    stage: "idle".into(),
                    label: "等待检查本地模型".into(),
                    percent: None,
                    error: None,
                    busy: false,
                },
                ready: false,
                gpu_checked: false,
                device_checked: None,
                warning,
                config_path: config_path.to_string_lossy().to_string(),
                model_path: String::new(),
                recordings_dir: recordings_dir.to_string_lossy().to_string(),
                current_recording_path: None,
                ollama_url: cfg.ollama.base_url.clone(),
                ollama_model: cfg.ollama.model.clone(),
                download: DownloadState {
                    busy: false,
                    prepared: false,
                    stage: "idle".into(),
                    label: "尚未准备识别模型".into(),
                    percent: None,
                    error: None,
                },
                update: UpdateState {
                    current_version: version,
                    status: "idle".into(),
                    message: "手动检查 GitHub 更新（包含 Beta）".into(),
                    version: None,
                    prerelease: None,
                    release_url: None,
                    download_url: None,
                },
                local_setup: initial_local_setup(),
                languages: cfg.languages.clone(),
                service: ServiceState {
                    provider: cfg.translation.provider.clone(),
                    ollama: cfg.ollama.clone(),
                    compatible: cfg.translation.compatible.clone(),
                    has_key: false,
                    local: true,
                },
                glossary: cfg.glossary.clone(),
                resolved_theme,
                metrics: Metrics::default(),
            };

            let local_app_data = std::env::var("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| user_data_dir.clone());

            let handle_ls = handle.clone();
            let local_setup = Arc::new(LocalSetupManager::new(
                local_app_data,
                user_data_dir.join("downloads"),
                move |ls_state| {
                    if let Some(b) = handle_ls.try_state::<Arc<SharedBackend>>() {
                        b.state.lock().unwrap().local_setup = ls_state;
                        b.broadcast();
                    }
                },
            ));

            let backend = Arc::new(SharedBackend {
                app: handle.clone(),
                config_path,
                settings_path,
                user_data_dir,
                recordings_dir,
                resources_dir,
                dev_root,
                secrets,
                config: Mutex::new(cfg.clone()),
                state: Mutex::new(initial_state),
                recorder: Mutex::new(None),
                sample_latencies: Mutex::new(Vec::new()),
                overlay_regions: Mutex::new(Vec::new()),
                drag: Mutex::new(None),
                download_target: Mutex::new(None),
                worker: tokio::sync::Mutex::new(None),
                translation: Mutex::new(None),
                local_setup,
            });
            backend.update_config_state();

            // Wire translation queue
            let b_cfg = Arc::clone(&backend);
            let b_res = Arc::clone(&backend);
            let b_drop = Arc::clone(&backend);
            let tq = TranslationQueue::new(
                move || {
                    let c = b_cfg.config.lock().unwrap().clone();
                    let k = b_cfg.translation_key();
                    (c, k)
                },
                move |sub| {
                    {
                        let mut st = b_res.state.lock().unwrap();
                        let updated = receive_translation(st.subtitle.as_ref(), sub.clone());
                        if updated.id == sub.id {
                            st.warning = sub.error.clone();
                            st.metrics.first_chinese_ms = updated.first_chinese_ms;
                        }
                        st.metrics.translation_ms = sub.translation_ms;
                        if sub.error.is_none() && sub.is_final != Some(false) {
                            if let Some(ref mut rec) = *b_res.recorder.lock().unwrap() {
                                let _ = rec.append_subtitle(&sub);
                            }
                            st.metrics.count += 1;
                            st.history.retain(|h| h.id != sub.id);
                            st.history.insert(0, sub.clone());
                            st.history.sort_by(|a, b| b.id.cmp(&a.id));
                            st.history.truncate(20);
                            let mut lats = b_res.sample_latencies.lock().unwrap();
                            lats.push(sub.latency_ms);
                            if lats.len() > 1000 {
                                let drain = lats.len() - 1000;
                                lats.drain(0..drain);
                            }
                            st.metrics.p50 = percentile(&lats, 0.5);
                            st.metrics.p95 = percentile(&lats, 0.95);
                        }
                        st.subtitle = Some(updated);
                    }
                    b_res.broadcast();
                },
                move || {
                    {
                        let mut st = b_drop.state.lock().unwrap();
                        st.metrics.dropped += 1;
                        st.warning = Some("处理速度低于播放速度，已跳过较旧的待处理语句".into());
                    }
                    b_drop.broadcast();
                },
            );
            *backend.translation.lock().unwrap() = Some(tq);

            app.manage(Arc::clone(&backend));

            // Create transparent overlay window after main window initializes
            let b_ov = Arc::clone(&backend);
            let app_ov = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                if app_ov.get_webview_window("overlay").is_none() {
                    let _ = tauri::WebviewWindowBuilder::new(
                        &app_ov,
                        "overlay",
                        tauri::WebviewUrl::App("index.html?view=overlay".into()),
                    )
                    .title("随译 LiveSub 悬浮字幕")
                    .inner_size(1000.0, 180.0)
                    .decorations(false)
                    .transparent(true)
                    .shadow(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .visible(false)
                    .build();
                }
                b_ov.apply_overlay(false);
            });

            // Hide control window to tray instead of quitting on X
            if let Some(ctrl) = app.get_webview_window("control") {
                let ctrl_clone = ctrl.clone();
                ctrl.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = ctrl_clone.hide();
                    }
                });
            }

            // System Tray
            let open_item = MenuItemBuilder::with_id("open", "打开主界面").build(app)?;
            let toggle_vis_item = MenuItemBuilder::with_id("toggle_vis", "显示 / 隐藏桌面字幕").build(app)?;
            let toggle_lock_item = MenuItemBuilder::with_id("toggle_lock", "锁定 / 解锁字幕位置").build(app)?;
            let reset_item = MenuItemBuilder::with_id("reset", "重置字幕位置").build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "退出 随译 LiveSub").build(app)?;
            let tray_menu = MenuBuilder::new(app)
                .items(&[&open_item, &toggle_vis_item, &toggle_lock_item, &reset_item, &quit_item])
                .build()?;

            let tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("随译 LiveSub · 实时双语字幕")
                .on_menu_event({
                    let b = Arc::clone(&backend);
                    move |app, event| match event.id().as_ref() {
                        "open" => {
                            if let Some(w) = app.get_webview_window("control") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "toggle_vis" => {
                            {
                                let mut st = b.state.lock().unwrap();
                                st.settings.overlay_visible = !st.settings.overlay_visible;
                            }
                            b.persist_settings();
                            b.apply_overlay(false);
                            b.broadcast();
                        }
                        "toggle_lock" => {
                            {
                                let mut st = b.state.lock().unwrap();
                                st.settings.locked = !st.settings.locked;
                                if st.settings.locked {
                                    st.settings.edit_mode = false;
                                }
                            }
                            b.persist_settings();
                            b.broadcast();
                        }
                        "reset" => {
                            b.apply_overlay(true);
                            b.persist_settings();
                            b.broadcast();
                        }
                        "quit" => {
                            let bq = Arc::clone(&b);
                            tauri::async_runtime::spawn(async move {
                                bq.dispose_worker().await;
                                bq.app.exit(0);
                            });
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(w) = tray.app_handle().get_webview_window("control") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = tray_builder.icon(icon).build(app);
            } else {
                let _ = tray_builder.build(app);
            }

            // Global shortcuts: Ctrl+Alt+S (start/stop), Ctrl+Alt+H (toggle overlay)
            let shortcut_s = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyS);
            let shortcut_h = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyH);
            let b_s = Arc::clone(&backend);
            let _ = app.global_shortcut().on_shortcut(shortcut_s, move |_app, _s, ev| {
                if ev.state == ShortcutState::Pressed {
                    let b = Arc::clone(&b_s);
                    tauri::async_runtime::spawn(async move {
                        let (running, selected, ready) = {
                            let st = b.state.lock().unwrap();
                            (st.running, st.selected_app.clone(), st.ready)
                        };
                        if running {
                            b.stop_capture("已暂停监听").await;
                        } else if let (Some(sel), true) = (selected, ready) {
                            if let Err(e) = b.start_capture(sel).await {
                                b.state.lock().unwrap().warning = Some(e);
                                b.broadcast();
                            }
                        }
                    });
                }
            });
            let b_h = Arc::clone(&backend);
            let _ = app.global_shortcut().on_shortcut(shortcut_h, move |_app, _s, ev| {
                if ev.state == ShortcutState::Pressed {
                    {
                        let mut st = b_h.state.lock().unwrap();
                        st.settings.overlay_visible = !st.settings.overlay_visible;
                    }
                    b_h.persist_settings();
                    b_h.apply_overlay(false);
                    b_h.broadcast();
                }
            });

            // 50ms cursor hit-test loop for transparent overlay click-through
            let b_hit = Arc::clone(&backend);
            tauri::async_runtime::spawn(async move {
                let mut last_interactive = true;
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    if let Some(overlay) = b_hit.app.get_webview_window("overlay") {
                        if !overlay.is_visible().unwrap_or(false) {
                            continue;
                        }
                        let is_locked = b_hit.state.lock().unwrap().settings.locked;
                        let is_dragging = b_hit.drag.lock().unwrap().is_some();
                        let interactive = if is_locked {
                            false
                        } else if is_dragging {
                            true
                        } else if let (Some((cx, cy)), Ok(pos)) = (get_cursor_pos(), overlay.outer_position()) {
                            let scale = overlay.scale_factor().unwrap_or(1.0);
                            let lx = (cx - pos.x) as f64 / scale;
                            let ly = (cy - pos.y) as f64 / scale;
                            let regions = b_hit.overlay_regions.lock().unwrap();
                            regions.iter().any(|r| {
                                lx >= r.x && lx <= r.x + r.width && ly >= r.y && ly <= r.y + r.height
                            })
                        } else {
                            false
                        };
                        if interactive != last_interactive {
                            last_interactive = interactive;
                            let _ = overlay.set_ignore_cursor_events(!interactive);
                        }
                    }
                }
            });

            // Initial background detection of local Ollama + Index setup & auto-check when model is ready
            let b_init = Arc::clone(&backend);
            tauri::async_runtime::spawn(async move {
                b_init.local_setup.detect(cfg.clone()).await;
                let mpath = model_directory(&b_init.config_path, &cfg);
                if model_prepared(&mpath) {
                    let _ = b_init.check_configuration().await;
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            list_apps,
            start_capture,
            stop_capture,
            check_device,
            open_config,
            open_models,
            update_settings,
            reset_position,
            download_model,
            save_languages,
            save_service,
            overlay_regions,
            drag_overlay,
            check_updates,
            open_update,
            detect_local_setup,
            prepare_local_setup,
            cancel_local_setup,
            list_recordings,
            delete_recording,
            export_recording_srt,
            read_recording_audio,
            open_recording_path,
            save_glossary,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LiveSub Tauri application");
}
