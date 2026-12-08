use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, Command};
use tokio::sync::{oneshot, Mutex};
use tokio::time::{timeout, Duration};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn terminate_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill.exe")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

struct RunningWorker {
    stdin: ChildStdin,
    pid: Option<u32>,
}

pub struct WorkerClient {
    executable: PathBuf,
    args: Vec<String>,
    env: HashMap<String, String>,
    running: Arc<Mutex<Option<RunningWorker>>>,
    on_event: Arc<dyn Fn(Value) + Send + Sync>,
    on_crashed: Arc<dyn Fn(String) + Send + Sync>,
}

impl WorkerClient {
    pub fn new<FEvent, FCrashed>(
        executable: PathBuf,
        args: Vec<String>,
        env: HashMap<String, String>,
        on_event: FEvent,
        on_crashed: FCrashed,
    ) -> Self
    where
        FEvent: Fn(Value) + Send + Sync + 'static,
        FCrashed: Fn(String) + Send + Sync + 'static,
    {
        Self {
            executable,
            args,
            env,
            running: Arc::new(Mutex::new(None)),
            on_event: Arc::new(on_event),
            on_crashed: Arc::new(on_crashed),
        }
    }

    pub async fn send(&self, command: Value) -> Result<(), String> {
        {
            let guard = self.running.lock().await;
            if guard.is_none() {
                drop(guard);
                self.launch().await?;
            }
        }
        let mut line = serde_json::to_string(&command).map_err(|e| e.to_string())?;
        line.push('\n');
        let mut guard = self.running.lock().await;
        let worker = guard
            .as_mut()
            .ok_or_else(|| "识别进程尚未就绪".to_string())?;
        worker
            .stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|_| "识别组件连接已中断".to_string())?;
        worker
            .stdin
            .flush()
            .await
            .map_err(|_| "识别组件连接已中断".to_string())?;
        Ok(())
    }

    async fn launch(&self) -> Result<(), String> {
        let mut cmd = Command::new(&self.executable);
        cmd.args(&self.args)
            .envs(&self.env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd
            .spawn()
            .map_err(|_| "无法启动识别组件，请检查运行文件是否完整".to_string())?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "无法连接识别组件输入流".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "无法连接识别组件输出流".to_string())?;

        {
            let mut guard = self.running.lock().await;
            *guard = Some(RunningWorker { stdin, pid });
        }

        let (ready_tx, ready_rx) = oneshot::channel::<Result<(), String>>();
        let ready_tx = Arc::new(Mutex::new(Some(ready_tx)));
        let running_clone = self.running.clone();
        let on_event = self.on_event.clone();
        let on_crashed = self.on_crashed.clone();

        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if line.len() > 100_000 {
                    continue;
                }
                match serde_json::from_str::<Value>(&line) {
                    Ok(msg) => {
                        if msg.get("type").and_then(|v| v.as_str()) == Some("worker_ready") {
                            if let Some(tx) = ready_tx.lock().await.take() {
                                let _ = tx.send(Ok(()));
                            }
                        }
                        on_event(msg);
                    }
                    Err(_) => {
                        on_crashed("识别进程返回了无效消息".to_string());
                    }
                }
            }

            let code = child
                .wait()
                .await
                .ok()
                .and_then(|s| s.code())
                .map(|c| c.to_string())
                .unwrap_or_else(|| "null".to_string());

            let still_same = {
                let mut guard = running_clone.lock().await;
                if guard.as_ref().and_then(|w| w.pid) == pid {
                    *guard = None;
                    true
                } else {
                    false
                }
            };

            if let Some(tx) = ready_tx.lock().await.take() {
                let _ = tx.send(Err(format!("识别进程启动失败（{code}）")));
            }
            if still_same {
                on_crashed(format!("识别进程已退出（{code}），可重新检查连接"));
            }
        });

        match timeout(Duration::from_secs(30), ready_rx).await {
            Ok(Ok(Ok(()))) => Ok(()),
            Ok(Ok(Err(e))) => Err(e),
            Ok(Err(_)) => Err("识别进程启动中断".to_string()),
            Err(_) => {
                if let Some(p) = pid {
                    terminate_tree(p);
                }
                *self.running.lock().await = None;
                Err("识别进程启动超时".to_string())
            }
        }
    }

    pub async fn dispose(&self) {
        let taken = {
            let mut guard = self.running.lock().await;
            guard.take()
        };
        if let Some(mut worker) = taken {
            let quit = format!("{}\n", json!({ "action": "quit" }));
            let _ = worker.stdin.write_all(quit.as_bytes()).await;
            let _ = worker.stdin.shutdown().await;
            if let Some(pid) = worker.pid {
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(3500)).await;
                    terminate_tree(pid);
                });
            }
        }
    }
}
