# Release Notes — v1.0.4

> 发布日期：2026-12-09
> 上一版本：v1.0.3

---

## ✨ 新功能

- **豆包账号支持**：新增豆包桌面客户端账号管理，与 TRAE 账号并列。支持从豆包客户端一键导入账号、查看额度、每日签到。
- **TRAE / 豆包双平台**：账号管理页按平台分 Tab，批量刷新、批量签到、批量删除仅作用于当前平台；有勾选时优先按勾选执行。
- **批量操作二次确认**：批量签到前弹窗确认范围，避免误操作。
- **账号卡片信息增强**：豆包账号卡片展示额度到期与 Cookie 续签时间，与 TRAE 账号保持一致。
- **设置页归属分组**：各设置项标注影响范围（TRAE 账号专属 / 所有账号），更清晰直观。
- **自动更新流程重构**：侧边栏版本入口 + 更新弹窗，展示版本差异、更新说明与下载进度。

## 🔧 问题修复

- 优化签到触发时机：改为应用启动、手动刷新时按需请求，不再高频轮询，降低账号被风控的概率。
- 提升豆包客户端登录态导入的成功率。
- 修复豆包 Tab 批量刷新误用 TRAE 接口的问题。
- 修复批量签到进度显示数量与实际范围不一致的问题。
- 修复若干界面与交互细节问题。

## 📦 下载

| 平台 | 下载 |
|---|---|
| macOS (Apple Silicon) | [.dmg](https://github.com/marscey/trae-jumper/releases/download/v1.0.4/TraeJumper-1.0.4-mac-arm64.dmg) |
| macOS (Intel) | [.dmg](https://github.com/marscey/trae-jumper/releases/download/v1.0.4/TraeJumper-1.0.4-mac-x64.dmg) |
| Windows | [.exe](https://github.com/marscey/trae-jumper/releases/download/v1.0.4/TraeJumper-1.0.4-win-x64-setup.exe) |

---

> 本工具仅供学习与技术研究使用，请自行评估使用风险。
