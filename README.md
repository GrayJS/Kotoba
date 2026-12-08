# 随译 LiveSub · 本地实时双语字幕

Windows 11 桌面程序（基于 **Tauri 2 + Rust + React 19**）：自动检测正在发声的应用，通过本地 Whisper 识别语音，交给本机 Ollama 或自定义兼容 API 翻译，在置顶透明悬浮窗中实时显示双语字幕，并支持自动保存录音与原文/译文对照文本。

默认组合为 **Whisper large-v3-turbo + 本机 Ollama Index-Translate-2B**，默认日语 → 简体中文。

从 [GitHub Releases](https://github.com/GrayJS/Kotoba/releases) 下载最新 Windows x64 安装包。

---

## 核心特性

- **轻量 Tauri 2 桌面架构**：基于 Rust 与系统 WebView2，安装包体积极小、内存占用低，支持系统托盘与全局快捷键。
- **分区工作台界面**：左侧分组导航分为「工作台（实时字幕 / 字幕外观 / 历史记录）」与「配置与系统（模型与服务 / 系统与诊断）」，支持深色 / 浅色 / 跟随系统主题。
- **自动检测发声应用**：空闲待命时自动检测正在播放声音的应用并默认选中；手动选择其他应用后优先保持手动选择。
- **自动记录录音与双语对照（默认开启）**：开始监听时自动录制 48kHz 立体声 WAV 音频（`audio.wav`），并实时生成带时间戳的原文/译文对照文件（`transcript.md` 与 `transcript.json`）；可在「历史记录」页按关键词快速搜索原文、译文或应用名。
- **透明置顶悬浮字幕**：字幕框外区域自动鼠标穿透，不干扰视频或游戏操作；按住字幕框本体即可直接拖动位置，并支持独立调节字号、透明度、宽度、双语模式与边听边显示。
- **隐私与安全**：识别音频始终留在本机；兼容 API 密钥经 Windows DPAPI 原生加密保存，绑定到准确的服务地址。

---

## 日常使用

1. 启动 **随译 LiveSub**。若尚未就绪，点击顶部提示前往「**模型与服务**」：
   - **步骤 01（语音识别）**：点击「一键下载识别模型」准备 Whisper `large-v3-turbo`（约 1.6 GB），按需选择 `GPU 加速` 或 `CPU`。
   - **步骤 02（翻译引擎）**：默认本机模式下点击「一键安装 Ollama + Index 并自动配置」，或切换至「在线 / 兼容 API」填写服务地址、模型与密钥。
   - 点击右上角「重新检查连接」，通过推理自检后即可开始。
2. 回到「**实时字幕**」页，选择源语音语言与译文语言；在目标应用播放声音后，程序会自动选中发声应用。
3. 确认「开启翻译时自动记录」开关状态（默认开启），点击「**开始监听**」（快捷键 `Ctrl+Alt+S`）。
4. **直接按住桌面字幕框拖动**调整位置，或在「**字幕外观**」页调节字号、背景透明度、宽度并预览不同底色效果。
5. 监听结束后，可在「**历史记录**」页搜索原文/译文、一键打开录音或对照 Markdown 文档。

关闭主窗口会最小化到系统托盘，右键托盘菜单可退出程序。全局快捷键：`Ctrl+Alt+S` 开始/暂停监听，`Ctrl+Alt+H` 显示/隐藏桌面字幕。

---

## 一键准备本机翻译环境

默认日语 → 简体中文配置无需手动填写路径或模型名。程序启动后自动检测本机 Ollama 服务与 `hf.co/IndexTeam/Index-Translate-2B-GGUF:Q4_K_M` 模型：
- 缺少组件时按需下载官方 `v0.40.15/OllamaSetup.exe` 并校验固定 SHA-256，支持断点续传与取消重试。
- 已有有效 Ollama 或模型直接复用，不覆盖自定义服务与模型配置。
- 服务仅监听本机 `127.0.0.1:11434`。

---

## 配置文件与数据目录

- **配置文件**：开发版位于项目根目录 `config.json`；安装版位于 `%APPDATA%\local.livesub.subtitles\config.json`（可在「系统与诊断」页一键打开）。
- **外观与偏好**：保存在应用数据目录的 `settings.json`。
- **API 密钥**：经 Windows DPAPI 原生加密保存至 `credentials.bin`，不写入明文配置。
- **自动记录目录**：保存在应用数据目录的 `recordings/<YYYY-MM-DD_HH-mm-ss>_<应用名>/`，包含 `audio.wav`、`transcript.md` 与 `transcript.json`。

```json
{
  "ollama": {
    "baseUrl": "http://127.0.0.1:11434",
    "model": "hf.co/IndexTeam/Index-Translate-2B-GGUF:Q4_K_M",
    "timeoutMs": 15000,
    "keepAlive": "5m"
  },
  "asr": {
    "modelPath": "models/whisper-large-v3-turbo",
    "device": "cuda",
    "gpuLibraryPath": ""
  },
  "languages": { "source": "ja", "target": "zh-CN" },
  "translation": {
    "provider": "ollama",
    "compatible": {
      "baseUrl": "https://your-service.example/v1",
      "model": "",
      "timeoutMs": 15000
    }
  }
}
```

---

## 开发与构建

需要 Windows 11 x64、Node.js 24、Rust 1.85+（Cargo）、uv、Visual Studio 2022 Build Tools（C++ 桌面工具与 Windows SDK）。

```powershell
npm install
npm run setup:python
npm run build:native
node scripts/fetch-gpu.mjs
npm run dev
```

常用验证与打包命令：

```powershell
npm run typecheck       # TypeScript 类型检查
npm run build:renderer  # Vite 前端构建
npm test                # Rust 后端单元测试 (cargo test)
npm run build:worker    # 打包独立 Whisper 工作进程
npm run build           # Tauri 2 生产构建与 NSIS 安装包
```

---

## 边界说明

- 按 Windows 应用**进程树**隔离采集。目标应用必须建立音频会话才会出现在列表中；普通窗口与无边框全屏支持悬浮覆盖，独占全屏不保证覆盖。
- DRM 保护或更高权限应用可能无法采集；程序不会自动退回系统全局采集。
- 支持手动在「系统与诊断」页检查 GitHub Releases 更新（含正式版与 Beta）。

第三方许可见 `THIRD_PARTY_NOTICES.md`。
