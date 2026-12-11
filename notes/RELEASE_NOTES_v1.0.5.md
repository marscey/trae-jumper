# Release Notes — v1.0.5

> 发布日期：2026-12-12
> 上一版本：v1.0.4

---

## ✨ 新功能

- **Windows 豆包客户端读取**：从豆包桌面客户端一键读取登录态现已支持 Windows，此前仅支持 macOS。
- **一键退出豆包并重试**：Windows 下读取时若检测到豆包客户端正在运行、数据被占用，弹窗会给出明确提示并提供「退出豆包并重试」按钮，一键关闭客户端后自动重新读取。
- **「需重新登录」状态**：OAuth 授权账号的凭证被服务端作废后（例如在客户端中退出了该账号），账号卡片会明确标记「需重新登录」，并隐藏无效的续签操作，重新授权一次即可恢复。
- **OAuth 账号使用提示**：添加账号、切换账号、账号来源标签悬停三处新增提示，说明 OAuth 授权账号与客户端共用登录凭证——若在客户端中退出该账号，凭证会失效并需要重新授权。

## 🔧 问题修复

- 修复 OAuth 授权账号切换到 TRAE 客户端后，TraeJumper 侧不显示「当前激活」标识的问题。
- 修复 OAuth 授权账号凭证失效后，后台仍持续无效续签、日志反复报错的问题；现在会正确识别并暂停续签。
- 修复添加账号弹窗在窗口较矮时内容被裁切的问题：弹窗中部改为可滚动，错误提示固定在按钮栏上方始终可见。

## 🎨 界面优化

- 四种登录方式的说明区域样式统一，结构保持一致。
- 「推荐」标识移至登录方式卡片右上角，不再单独占用一行。
- 豆包客户端读取的使用提示按平台区分：Windows 提示先退出客户端，macOS 提示钥匙串授权。

## 📦 下载

| 平台 | 下载 |
|---|---|
| macOS (Apple Silicon) | [.dmg](https://github.com/marscey/trae-jumper/releases/download/v1.0.5/TraeJumper-1.0.5-mac-arm64.dmg) |
| macOS (Intel) | [.dmg](https://github.com/marscey/trae-jumper/releases/download/v1.0.5/TraeJumper-1.0.5-mac-x64.dmg) |
| Windows | [.exe](https://github.com/marscey/trae-jumper/releases/download/v1.0.5/TraeJumper-1.0.5-win-x64-setup.exe) |

---

> 本工具仅供学习与技术研究使用，请自行评估使用风险。
