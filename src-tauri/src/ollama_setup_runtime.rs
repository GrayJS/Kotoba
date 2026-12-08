use crate::config::{INDEX_MODEL, LOCAL_OLLAMA_URL};
use crate::setup_download::{download_verified_file, SetupProgressEvent, OLLAMA_INSTALLER};
use futures_util::StreamExt;
use reqwest::redirect::Policy;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub async fn probe_local_ollama() -> Result<bool, String> {
    let client = reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_millis(3500))
        .build()
        .map_err(|e| e.to_string())?;

    let ver_res = client
        .get(format!("{LOCAL_OLLAMA_URL}/api/version"))
        .send()
        .await
        .map_err(|_| "无法连接本机 Ollama".to_string())?;
    if !ver_res.status().is_success() {
        return Err("本机地址未返回有效 Ollama 服务".to_string());
    }
    let ver_json: Value = ver_res
        .json()
        .await
        .map_err(|_| "本机地址未返回有效 Ollama 服务".to_string())?;
    if ver_json.get("version").and_then(|v| v.as_str()).is_none() {
        return Err("本机地址未返回有效 Ollama 服务".to_string());
    }

    let tags_res = client
        .get(format!("{LOCAL_OLLAMA_URL}/api/tags"))
        .send()
        .await
        .map_err(|_| "无法读取本机 Ollama 模型列表".to_string())?;
    if !tags_res.status().is_success() {
        return Err("无法读取本机 Ollama 模型列表".to_string());
    }
    let tags: Value = tags_res
        .json()
        .await
        .map_err(|_| "本机 Ollama 模型列表格式无效".to_string())?;
    let models = tags
        .get("models")
        .and_then(|m| m.as_array())
        .ok_or_else(|| "本机 Ollama 模型列表格式无效".to_string())?;

    let has_model = models.iter().any(|m| {
        m.get("name").and_then(|v| v.as_str()) == Some(INDEX_MODEL)
            || m.get("model").and_then(|v| v.as_str()) == Some(INDEX_MODEL)
    });
    Ok(has_model)
}

fn is_nonempty_file(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
}

pub async fn find_ollama(local_app_data: &Path) -> Option<PathBuf> {
    let mut dirs = vec![local_app_data.join("Programs").join("Ollama")];
    if let Ok(path_var) = std::env::var("PATH") {
        for part in std::env::split_paths(&path_var) {
            if part.is_absolute() {
                dirs.push(part);
            }
        }
    }
    for dir in dirs {
        let exe = dir.join("ollama.exe");
        if is_nonempty_file(&exe) {
            return Some(exe);
        }
    }
    None
}

async fn port_occupied() -> bool {
    tokio::time::timeout(
        Duration::from_secs(1),
        TcpStream::connect(("127.0.0.1", 11434)),
    )
    .await
    .map(|r| r.is_ok())
    .unwrap_or(false)
}

pub async fn install_ollama<F>(
    cache_dir: &Path,
    local_app_data: &Path,
    progress: F,
    cancelled: Arc<AtomicBool>,
) -> Result<PathBuf, String>
where
    F: Fn(SetupProgressEvent),
{
    if port_occupied().await {
        return Err("11434 端口已有服务，但未能验证为可用 Ollama；请先检查本机服务".to_string());
    }
    let file = cache_dir.join("OllamaSetup-0.40.15.exe");
    download_verified_file(&OLLAMA_INSTALLER, &file, &progress, cancelled.clone()).await?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("ABORTED".to_string());
    }
    if let Some(existing) = find_ollama(local_app_data).await {
        return Ok(existing);
    }
    if port_occupied().await {
        return Err("本机 Ollama 服务在下载期间发生变化，请重新检测后继续；已保留安装包缓存".to_string());
    }
    progress(SetupProgressEvent {
        stage: "runtime-install".to_string(),
        label: "正在安装官方 Ollama 到当前用户目录，请稍候".to_string(),
        percent: None,
        completed_bytes: None,
        total_bytes: None,
    });

    let target_dir = local_app_data.join("Programs").join("Ollama");
    let mut cmd = Command::new(&file);
    cmd.args([
        "/VERYSILENT",
        "/SUPPRESSMSGBOXES",
        "/NORESTART",
        "/SP-",
        &format!("/DIR={}", target_dir.display()),
    ])
    .env("OLLAMA_HOST", "127.0.0.1:11434")
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let status = tokio::time::timeout(Duration::from_secs(15 * 60), cmd.status())
        .await
        .map_err(|_| "Ollama 安装超过 15 分钟，请等待系统安装完成后重新检测".to_string())?
        .map_err(|_| "无法运行已校验的 Ollama 安装程序，请检查系统权限".to_string())?;
    if !status.success() {
        return Err(format!(
            "Ollama 安装程序未成功完成（退出码 {}），请重试",
            status.code().unwrap_or(-1)
        ));
    }

    find_ollama(local_app_data)
        .await
        .ok_or_else(|| "安装结束后未找到 Ollama，请重新检测或重试".to_string())
}

pub async fn start_ollama(executable: &Path, cancelled: Arc<AtomicBool>) -> Result<(), String> {
    if probe_local_ollama().await.is_ok() {
        return Ok(());
    }
    let occupied = port_occupied().await;
    if !occupied {
        let gui = executable
            .parent()
            .map(|p| p.join("ollama app.exe"))
            .filter(|p| p.exists());
        let mut cmd = match gui {
            Some(ref g) => Command::new(g),
            None => {
                let mut c = Command::new(executable);
                c.arg("serve");
                c
            }
        };
        cmd.env("OLLAMA_HOST", "127.0.0.1:11434")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.spawn()
            .map_err(|_| "无法启动已有 Ollama，请检查运行组件".to_string())?;
    }

    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline {
        if cancelled.load(Ordering::Relaxed) {
            return Err("ABORTED".to_string());
        }
        if probe_local_ollama().await.is_ok() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    if occupied {
        Err("11434 端口被占用或 Ollama 尚未就绪，请检查服务后重试".to_string())
    } else {
        Err("Ollama 服务启动超时，请重新检测；程序不会替换已有模型".to_string())
    }
}

pub async fn pull_index<F>(progress: F, cancelled: Arc<AtomicBool>) -> Result<(), String>
where
    F: Fn(SetupProgressEvent),
{
    progress(SetupProgressEvent {
        stage: "model-pull".to_string(),
        label: "连接模型源，开始安装 Index 翻译模型".to_string(),
        percent: None,
        completed_bytes: None,
        total_bytes: None,
    });

    let client = reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .map_err(|e| e.to_string())?;

    let response = client
        .post(format!("{LOCAL_OLLAMA_URL}/api/pull"))
        .json(&json!({ "model": INDEX_MODEL, "stream": true }))
        .send()
        .await
        .map_err(|_| "无法连接本机 Ollama 下载接口，请重新检测后重试".to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Index 下载请求失败（HTTP {}），请重试",
            response.status().as_u16()
        ));
    }

    let mut stream = response.bytes_stream();
    let mut pending = String::new();
    let mut success = false;

    let mut handle_line = |text: &str| -> Result<(), String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let msg: Value = serde_json::from_str(trimmed)
            .map_err(|_| "Ollama 下载返回了无效进度，请重试".to_string())?;
        if msg.get("error").is_some() {
            return Err("Index 模型下载失败，请检查网络、磁盘空间及 Ollama 后重试".to_string());
        }
        let status = msg.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if status == "success" {
            success = true;
        }
        let total = msg.get("total").and_then(|v| v.as_u64());
        let completed = msg.get("completed").and_then(|v| v.as_u64());
        if let (Some(t), Some(c)) = (total, completed) {
            if t > 0 && c <= t {
                progress(SetupProgressEvent {
                    stage: "model-pull".to_string(),
                    label: "下载 Index 模型 · 当前文件".to_string(),
                    total_bytes: Some(t),
                    completed_bytes: Some(c),
                    percent: Some((c * 100 / t).min(100)),
                });
                return Ok(());
            }
        }
        let label = if status == "success" {
            "Index 模型文件已准备"
        } else if status.to_lowercase().contains("verif") || status.to_lowercase().contains("writ") {
            "Ollama 正在校验并保存 Index 模型"
        } else {
            "正在连接模型源并准备 Index 下载"
        };
        progress(SetupProgressEvent {
            stage: "model-pull".to_string(),
            label: label.to_string(),
            percent: None,
            completed_bytes: None,
            total_bytes: None,
        });
        Ok(())
    };

    while let Some(chunk_res) = tokio::time::timeout(Duration::from_secs(120), stream.next())
        .await
        .map_err(|_| "Index 下载长时间没有响应，可重试续传".to_string())?
    {
        if cancelled.load(Ordering::Relaxed) {
            return Err("ABORTED".to_string());
        }
        let chunk = chunk_res.map_err(|_| "Index 下载连接提前结束，可重试继续下载".to_string())?;
        pending.push_str(&String::from_utf8_lossy(&chunk));
        if pending.len() > 1024 * 1024 {
            return Err("Ollama 下载进度消息过大，已停止读取".to_string());
        }
        while let Some(idx) = pending.find('\n') {
            let line = pending[..idx].to_string();
            pending.drain(..=idx);
            handle_line(&line)?;
        }
    }
    handle_line(&pending)?;
    if !success {
        return Err("Index 下载连接提前结束，可重试继续下载".to_string());
    }
    Ok(())
}
