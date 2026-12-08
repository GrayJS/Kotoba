use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, Clone)]
pub struct DownloadManifest {
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

pub const OLLAMA_INSTALLER: DownloadManifest = DownloadManifest {
    url: "https://github.com/ollama/ollama/releases/download/v0.40.15/OllamaSetup.exe",
    sha256: "106ef3d2a02437810fba6f574914b1413c512ea84ddd4f184c8e7f434b6f5564",
    size: 1_689_667_936,
};

#[derive(Debug, Clone)]
pub struct SetupProgressEvent {
    pub stage: String,
    pub label: String,
    pub percent: Option<u64>,
    pub completed_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
}

async fn file_size(path: &Path) -> u64 {
    fs::metadata(path).await.map(|m| m.len()).unwrap_or(0)
}

async fn verify_sha256<F>(
    path: &Path,
    manifest: &DownloadManifest,
    progress: &F,
    cancelled: &Arc<AtomicBool>,
) -> Result<bool, String>
where
    F: Fn(SetupProgressEvent),
{
    if file_size(path).await != manifest.size {
        return Ok(false);
    }
    let mut file = fs::File::open(path)
        .await
        .map_err(|e| format!("读取安装包失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut completed = 0u64;
    let mut last = Instant::now();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("ABORTED".to_string());
        }
        let n = file
            .read(&mut buf)
            .await
            .map_err(|e| format!("校验安装包读取失败：{e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        completed += n as u64;
        if last.elapsed() > Duration::from_millis(200) {
            last = Instant::now();
            progress(SetupProgressEvent {
                stage: "runtime-verify".to_string(),
                label: "校验官方 Ollama 安装包 SHA-256".to_string(),
                completed_bytes: Some(completed),
                total_bytes: Some(manifest.size),
                percent: Some((completed * 100 / manifest.size).min(100)),
            });
        }
    }
    Ok(hex::encode(hasher.finalize()) == manifest.sha256)
}

pub async fn download_verified_file<F>(
    manifest: &DownloadManifest,
    destination: &Path,
    progress: F,
    cancelled: Arc<AtomicBool>,
) -> Result<(), String>
where
    F: Fn(SetupProgressEvent),
{
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("创建下载目录失败：{e}"))?;
    }
    if verify_sha256(destination, manifest, &progress, &cancelled).await? {
        return Ok(());
    }

    let partial = destination.with_extension("exe.part");
    let mut completed = file_size(&partial).await;
    if completed > manifest.size {
        let _ = fs::remove_file(&partial).await;
        completed = 0;
    }

    if completed < manifest.size {
        progress(SetupProgressEvent {
            stage: "runtime-download".to_string(),
            label: "下载官方 Ollama 0.40.15 安装包".to_string(),
            completed_bytes: Some(completed),
            total_bytes: Some(manifest.size),
            percent: Some((completed * 100 / manifest.size).min(100)),
        });

        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("初始化下载客户端失败：{e}"))?;

        let mut req = client.get(manifest.url);
        if completed > 0 {
            req = req.header("Range", format!("bytes={completed}-"));
        }

        let response = req
            .send()
            .await
            .map_err(|_| "Ollama 下载连接超时，可重试续传".to_string())?;
        if !response.status().is_success() {
            return Err(format!(
                "Ollama 安装包下载失败（HTTP {}），请重试",
                response.status().as_u16()
            ));
        }

        let is_206 = response.status().as_u16() == 206;
        let append = is_206
            && response
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.starts_with(&format!("bytes {completed}-")))
                .unwrap_or(false);
        if is_206 && !append {
            return Err("下载续传范围不正确，请重试".to_string());
        }
        if !append {
            completed = 0;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&partial)
            .await
            .map_err(|e| format!("打开临时安装包失败：{e}"))?;

        let mut stream = response.bytes_stream();
        let mut last = Instant::now();
        while let Some(chunk_res) = tokio::time::timeout(Duration::from_secs(60), stream.next())
            .await
            .map_err(|_| "Ollama 下载连接超时，可重试续传".to_string())?
        {
            if cancelled.load(Ordering::Relaxed) {
                return Err("ABORTED".to_string());
            }
            let chunk = chunk_res.map_err(|_| "Ollama 下载中断，可重试续传".to_string())?;
            completed += chunk.len() as u64;
            if completed > manifest.size {
                return Err("安装包大小不符合官方记录，已停止下载".to_string());
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("写入安装包失败：{e}"))?;
            if last.elapsed() > Duration::from_millis(150) {
                last = Instant::now();
                progress(SetupProgressEvent {
                    stage: "runtime-download".to_string(),
                    label: "下载官方 Ollama 0.40.15 安装包".to_string(),
                    completed_bytes: Some(completed),
                    total_bytes: Some(manifest.size),
                    percent: Some((completed * 100 / manifest.size).min(100)),
                });
            }
        }
        file.flush().await.ok();
        if completed != manifest.size {
            return Err("安装包下载未完成，重试将复用已下载部分".to_string());
        }
        progress(SetupProgressEvent {
            stage: "runtime-download".to_string(),
            label: "Ollama 安装包下载完成".to_string(),
            completed_bytes: Some(completed),
            total_bytes: Some(manifest.size),
            percent: Some(100),
        });
    }

    if !verify_sha256(&partial, manifest, &progress, &cancelled).await? {
        let _ = fs::remove_file(&partial).await;
        return Err("Ollama 安装包 SHA-256 校验失败，请重新下载".to_string());
    }
    let _ = fs::remove_file(destination).await;
    fs::rename(&partial, destination)
        .await
        .map_err(|e| format!("保存安装包失败：{e}"))?;
    Ok(())
}
