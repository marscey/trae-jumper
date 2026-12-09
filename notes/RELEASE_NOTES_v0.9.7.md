# Release Notes — v0.9.7

> 发布日期：2026-08-17
> 上一版本：原项目 Yang-505/Trae-Account-Manager

---

## ✨ 新功能

- **多应用变体支持**：同时支持 TRAE CN（国内版）、TRAE WORK、Trae（国际版），设置页可随时切换目标应用，机器码、安装路径、登录站点随之自动变更。
- **系统托盘**：关闭窗口后隐藏到托盘，左键恢复窗口，右键菜单退出。
- **单实例运行**：避免多开冲突，登录窗口不受影响。
- **清空数据**：一键删除所有账号数据，操作前弹出危险确认。
- **账号切换优化**：自动关闭 Trae → 清除旧登录态 → 写入新账号 → 重新打开客户端。
- **导入导出**：账号数据可导出为 JSON 文件，也可从 JSON 恢复，并保留原账号名称。

## 🔧 改进

- **跨平台支持**：进程检测、数据目录与安装路径扫描适配 macOS 与 Windows；Windows 提供 NSIS / MSI 安装包。
- **本地存储加密**：账号数据采用加密存储，并自动识别、迁移旧版明文数据。

## 📦 下载

| 平台 | 文件 |
|------|------|
| macOS (Apple Silicon) | `TraeJumper-0.9.7-mac-arm64.dmg` |
| macOS (Intel) | `TraeJumper-0.9.7-mac-x64.dmg` |
| Windows x64 (NSIS) | `TraeJumper-0.9.7-win-x64-setup.exe` |
| Windows x64 (MSI) | `TraeJumper-0.9.7-win-x64.msi` |

> macOS 首次运行若提示「应用已损坏」，可在终端执行：
> `sudo xattr -rd com.apple.quarantine /Applications/TraeJumper.app`

## 📋 升级建议

- 本版本为 fork 后首次发布，从原项目升级请先备份账号数据。
- 首次使用请在设置页选择目标 Trae 应用变体。

## ⚠️ 免责声明

本工具仅供学习和技术研究使用。使用过程中可能涉及绕过软件账号切换限制，使用者需自行评估并承担全部风险；请勿用于商业用途，不得用于绕过软件正当授权机制。

---

- 源代码：[GitHub](https://github.com/marscey/trae-jumper)
- 问题反馈：[Issues](https://github.com/marscey/trae-jumper/issues)
