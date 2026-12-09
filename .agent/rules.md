# 随译 LiveSub 开发与维护规则

## 1. 架构与契约约定
- **前后端类型同步**：修改 `src-tauri/src/types.rs` 中任意 `#[serde(rename_all = "camelCase")]` 字段时，必须同步更新 `src/shared.ts` 与 `src/bridge.ts`。
- **异步任务派生**：在 Tauri 主线程 `setup()` 或可能从同步上下文调用的 Rust 模块中，**禁止使用 `tokio::spawn`**，统一使用 `tauri::async_runtime::spawn`，否则会触发 `there is no reactor running` panic。
- **Worker 协议字段**：`python/worker.py` 发送 `transcript` 事件时使用 `japanese`、`sourceLanguage` 及浮点毫秒 `startedAt`/`endedAt`；Rust 侧解析时需兼容整型与浮点时间戳，并处理全部错误事件（`device_error`、`capture_error`、`capture_ended`、`recognition_error`、`dropped`）。
- **CSP 与本地媒体**：`src-tauri/tauri.conf.json` 保持严格 CSP；应用内回放录音通过 `read_recording_audio` 返回二进制字节并创建 `blob:` URL（已配置 `media-src 'self' blob:`）。
- **路径安全**：所有打开/删除/导出记录的命令必须校验目标路径严格位于 `recordings_dir` 内，拒绝路径穿越。

## 2. UI 与交互规范
- **品牌与色彩**：统一使用 **随译 LiveSub** 品牌名与晴空钴蓝（`#3B82F6 → #1D4ED8`）深/浅双色语义化 Design Tokens（`src/styles/tokens.css`），不引入硬编码颜色覆盖。
- **分组导航动效**：`Sidebar.tsx` 中的导航项按「工作台 / 配置与系统」分组；同组切换平滑滑动指示条，跨组切换淡入淡出，禁止跨组长距离滑动。
- **无死区热区**：列表项（音频应用、历史会话）采用外层全宽按钮 + 内层视觉卡片，相邻项之间不留点击死区；小图标按钮热区不小于 `32×32px`。
- **主题切换无闪烁**：不要在全局 `button` 选择器上添加 `background-color` 过渡，确保深/浅主题切换瞬间同步。

## 3. Windows 平台注意事项
- **WebView2 沙箱环境**：在受限作业对象（Job Object UI Handle 隔离）的自动化终端内直接启动 `livesub.exe` 可能触发 `HRESULT 0x80070578`，属沙箱隔离限制；请在普通桌面终端运行 `npm run dev` 进行实机验证。
- **悬浮窗初始化**：`overlay` 窗口在 `setup()` 中延迟异步创建，避免与主窗口争抢 WebView2 环境初始化；`locked: true` 时 50ms 命中循环强制 `set_ignore_cursor_events(true)`。
- **系统主题跟随**：通过 Windows 注册表 `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme` 读取真实系统浅/深色状态。

## 4. 发版前自检清单
1. 同步更新版本号：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`。
2. 运行全量校验：
   - `npm run typecheck`
   - `npm run build:renderer`
   - `npm test`（确保 `Cargo.lock` 同步且所有 Rust 单元测试通过）
   - `python -m py_compile python/worker.py`
3. 确认 `.gitignore` 排除了 `src-tauri/target/`、`src-tauri/gen/`、`build/`、`dist/`、`config.json`、`*.wav`。
4. 提交并推送 `main` 与 `vX.Y.Z` 标签（触发 `.github/workflows/release.yml` 自动构建并上传 Windows NSIS 安装包）。
