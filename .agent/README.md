# `.agent` 项目维护手册（随译 LiveSub）

本目录沉淀了 **随译 LiveSub** 的架构说明、维护规则与发版清单，供后续接手本项目的 AI Agent 或开发者快速上手，避免重复踩坑。

## 文档导航

- [architecture.md](./architecture.md)：整体架构、进程边界、目录结构与全部 Tauri IPC 契约。
- [rules.md](./rules.md)：前端 UI 规范、Rust/Python 后端约定、Windows 平台已知注意事项及发版步骤。

## 快速命令

```powershell
# 开发运行（Vite + Tauri 2）
npm run dev

# 类型检查与前端构建
npm run typecheck
npm run build:renderer

# Rust 后端单元测试
npm test

# 编译 Windows 进程音频采集组件
npm run build:native

# 生产打包（生成 NSIS 安装包）
npm run build
```
