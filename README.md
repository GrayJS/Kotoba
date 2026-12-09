<div align="center">
  <img src="assets/logo.svg" width="84" height="84" alt="随译 LiveSub Logo" />
  <h1>随译 LiveSub</h1>
  <p><strong>Windows 本地实时多语言双语字幕工具（Tauri 2 + Rust + React 19）</strong></p>
  <p>自动检测发声应用 · 本地 Whisper 语音识别 · Ollama / 兼容 API 翻译 · 透明悬浮字幕 · 自动录音与双语对照检索</p>
</div>

---

## 界面预览

### 实时字幕工作台（深色模式）
自动检测正在发声的应用并默认选中，实时显示音量电平、桌面悬浮字幕预览，并默认开启自动录音与双语对照记录。

![实时字幕工作台](docs/screenshots/live-dark.png)

### 字幕外观与防误触锁定
支持暗色视频 / 桌面壁纸 / 浅色网页底色预览，自定义译文字号、透明度、最大宽度、原文/译文颜色、显示行数，以及「锁定字幕位置（完全鼠标穿透）」。

![字幕外观](docs/screenshots/appearance-dark.png)

### 历史记录检索、音频回放与 SRT 导出（浅色模式）
按关键词实时检索历次会话的原文、译文与应用名称；支持应用内播放录音、点击任意句子跳转回听、一键导出双语 `.srt` 字幕与管理历史会话。

![历史记录](docs/screenshots/recordings-light.png)

---

## 核心特性

- **轻量 Tauri 2 桌面架构**：基于 Rust 与系统 WebView2，相比 Electron 显著减小安装包体积与常驻内存，支持系统托盘与全局快捷键。
- **分区工作台与真·跟随系统主题**：左侧分组导航（工作台 / 配置与系统），读取 Windows 系统主题实现「跟随系统 / 浅色 / 深色」自动切换。
- **自动检测发声应用**：空闲待命时每 3 秒静默检测正在发声的应用并默认选中，同时尊重用户手动选择。
- **启动自动连接自检**：本地识别模型就绪时启动即在后台自动自检，打开软件即可开听。
- **自动记录与内置回放（默认开启）**：录制轻量 16kHz 单声道 WAV 音频（体积仅为 48kHz 立体声的 1/6），实时写入带时间戳的 `transcript.md` 与 `transcript.json`，支持关键词查找、点击句子跳转回听、一键导出 `.srt` 与删除记录。
- **自定义术语与人名词典（Glossary）**：在「模型与服务」页添加专有名词/角色名对照，自动注入翻译提示词提升准确度。
- **悬浮字幕完全锁定**：支持开启「锁定字幕位置（完全穿透）」，看全屏视频或玩游戏时绝不误拖。
- **隐私与安全**：识别音频始终留在本机；兼容 API 密钥经 Windows DPAPI 原生加密保存，严格绑定服务地址。

---

## 快速上手

1. 从 [GitHub Releases](https://github.com/GrayJS/LiveSub/releases) 下载 Windows x64 安装包（或自行编译）。
2. 首次启动后进入「**模型与服务**」：
   - **01 语音识别**：点击「一键下载识别模型」准备 Whisper `large-v3-turbo`（约 1.6 GB），选择 `GPU 加速` 或 `CPU`。
   - **02 翻译引擎**：默认本机模式下点击「一键安装 Ollama + Index 并自动配置」，或切换「在线 / 兼容 API」填写地址、模型与密钥。
   - **03 术语词典（可选）**：按需添加常用专有名词或角色名固定译法。
3. 回到「**实时字幕**」页，播放任意应用音频等待自动选中，点击「**开始监听**」（快捷键 `Ctrl+Alt+S`）。
4. 快捷键：`Ctrl+Alt+S` 开始/暂停监听，`Ctrl+Alt+H` 显示/隐藏桌面字幕；关闭主窗口最小化到托盘，托盘右键可快速切换显示/锁定或退出。

---

## 配置文件与数据目录

开发版配置位于项目根目录 `config.json`；安装版数据存放于 `%APPDATA%\local.livesub.subtitles\`：
- `config.json`：服务配置、模型路径、语言对与自定义术语表（`glossary`）
- `settings.json`：主题、字号、透明度、颜色、最大行数、锁定状态、位置与自动记录偏好
- `credentials.bin`：Windows DPAPI 加密保存的兼容 API 密钥
- `recordings/<时间_应用名>/`：`audio.wav`（16kHz 单声道）、`transcript.md`、`transcript.json`、`transcript.srt`

---

## 开发、构建与维护

需要 Windows 11 x64、Node.js 24、Rust 1.85+、uv、Visual Studio 2022 Build Tools（C++ 桌面工具与 Windows SDK）。

```powershell
npm install
npm run setup:python
npm run build:native
node scripts/fetch-gpu.mjs
npm run dev
```

常用命令：

```powershell
npm run typecheck       # TypeScript 类型检查
npm run build:renderer  # Vite 前端构建
npm test                # Rust 后端单元测试 (cargo test)
npm run build           # Tauri 2 生产构建与 NSIS 安装包
```

架构说明、IPC 契约与维护规范见 [`.agent/`](.agent/README.md)。第三方许可见 `THIRD_PARTY_NOTICES.md`。
