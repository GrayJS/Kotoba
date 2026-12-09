# 随译 LiveSub 架构说明

## 1. 多进程架构

```text
+-------------------------------------------------------------------+
|  Tauri 2 主进程 (src-tauri/src/lib.rs · Rust + Tokio)             |
|  - 双窗口管理：control（主控制台） + overlay（透明置顶悬浮字幕）  |
|  - 系统托盘、单实例锁、全局快捷键 (Ctrl+Alt+S / Ctrl+Alt+H)       |
|  - 50ms Win32 光标命中检测：支持透明穿透 / 拖拽 / 锁定防误触      |
|  - Windows DPAPI 密钥加密 (secrets.rs)                            |
|  - 翻译队列与修订合并 (pipeline.rs / subtitles.rs / ollama.rs)    |
|  - 双语记录落盘、SRT 导出与检索 (recordings.rs)                   |
|  - 本机 Ollama + Index 一键部署与 SHA-256 校验 (local_setup.rs)   |
+-------------------+-------------------------+---------------------+
                    | Tauri IPC / Events      | NDJSON stdio
                    v                         v
+-------------------------------+   +-------------------------------+
|  React 19 + Vite 前端 (src/)  |   |  Python Whisper 进程          |
|  - src/bridge.ts (IPC 适配)   |   |  (python/worker.py)           |
|  - Sidebar 分组导航           |   |  - faster-whisper large-v3    |
|  - 5 个主视图 + Overlay 视图  |   |  - 16kHz 单声道 WAV 自动录音  |
+-------------------------------+   +---------------+---------------+
                                                    | PCM16 stdout
                                                    v
                                    +-------------------------------+
                                    |  WASAPI 进程音频采集          |
                                    |  (build/native/loopback.exe)  |
                                    +-------------------------------+
```

## 2. 目录职责

| 目录 / 文件 | 职责 |
| --- | --- |
| `src/bridge.ts` | 唯一调用 `@tauri-apps/api` 的前端适配层，封装全部 25 个命令与 `state:changed` 事件 |
| `src/shared.ts` | 前后端共享数据结构定义（与 `src-tauri/src/types.rs` 保持 `camelCase` 一致） |
| `src/components/` | `Sidebar.tsx`（分组导航）、`BrandLogo.tsx`、`Icons.tsx`、`Controls.tsx` |
| `src/views/` | `LiveView`、`AppearanceView`、`RecordingsView`、`ModelsView`、`SystemView`、`OverlayView` |
| `src/styles/` | `tokens.css`（晴空蓝深浅 Design Tokens）、`app.css`、`overlay.css` |
| `src-tauri/src/` | Rust 后端模块（`lib.rs`, `types.rs`, `config.rs`, `secrets.rs`, `pipeline.rs`, `subtitles.rs`, `ollama.rs`, `recordings.rs`, `worker_client.rs`, `local_setup.rs`, `ollama_setup_runtime.rs`, `setup_download.rs`, `updates.rs`） |
| `python/worker.py` | 本地 Whisper 识别、VAD 分句与 16kHz 单声道 WAV 录制 |
| `native/` | Windows WASAPI 进程级环回采集（编译至 `build/native/loopback.exe`） |
| `assets/logo.svg` | 品牌矢量源文件（修改后运行 `npx tauri icon` 重新生成图标） |

## 3. 应用数据目录结构

运行态数据存放于 `%APPDATA%\local.livesub.subtitles\`（开发模式 `config.json` 位于仓库根目录）：
- `config.json`：服务地址、模型路径、语言对、自定义术语表 (`glossary`)
- `settings.json`：主题、字号、透明度、颜色、最大行数、锁定状态、悬浮窗位置、自动记录开关
- `credentials.bin`：Windows DPAPI 加密的兼容 API 密钥（按精确 URL 绑定）
- `recordings/<YYYY-MM-DD_HH-mm-ss>_<app>/`：`audio.wav`（16kHz 单声道）、`transcript.md`、`transcript.json`、按需生成的 `transcript.srt`
- `models/`、`downloads/`：Whisper 模型与 Ollama 安装包缓存
