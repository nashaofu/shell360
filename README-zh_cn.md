# Shell360

![画廊](./resources/screenshots/gallary.jpg)

<p align="center">
  <a href="./README.md">English</a> | <span>简体中文</span>
</p>

<p align="center">
  Shell360 是一款 跨平台的 SSH & SFTP 客户端，支持 Windows、macOS、Linux、Android 和 iOS。
无论是远程开发、服务器管理，还是安全文件传输，Shell360 都能为你提供一致、流畅且安全的使用体验。
</p>

## 快速安装

- macOS

  ```
  brew install --cask shell360
  ```

- Windows

  ```
  winget install nashaofu.shell360
  # or
  scoop install shell360
  ```

## 下载

下载适用于您平台的最新版本 Shell360：

<p align="center">
  <a href="https://apps.apple.com/app/shell360/id6502880351">
    <img src="./resources/app-store.svg" width="123" alt="Download on the App Store" />
  </a>
  <a href="https://play.google.com/store/apps/details?id=com.nashaofu.shell360">
    <img src="./resources/GooglePlay.png" width="140" alt="Download on Google Play" />
  </a>
  <a href="https://appgallery.huawei.com/app/detail?id=com.nashaofu.shell360">
    <img src="./resources/AppGallery.svg" width="119" alt="Download on App Gallery" />
  </a>
</p>
<p align="center">
  <a href="https://github.com/nashaofu/shell360/releases">
    <img
      src="https://img.shields.io/badge/Download%20for%20Windows-blue?style=for-the-badge"
      alt="Download for Windows"
    />
  </a>
  <a href="https://github.com/nashaofu/shell360/releases">
    <img src="https://img.shields.io/badge/Download%20for%20macOS-blue?style=for-the-badge" alt="Download for macOS" />
  </a>
  <a href="https://github.com/nashaofu/shell360/releases">
    <img src="https://img.shields.io/badge/Download%20for%20Linux-blue?style=for-the-badge" alt="Download for Linux" />
  </a>
  <a href="https://github.com/nashaofu/shell360/releases">
    <img
      src="https://img.shields.io/badge/Download%20for%20Android-blue?style=for-the-badge"
      alt="Download for Android"
    />
  </a>
    <a href="https://github.com/nashaofu/shell360/releases">
    <img
      src="https://img.shields.io/badge/Download%20for%20HarmonyOS-blue?style=for-the-badge"
      alt="Download for HarmonyOS"
    />
  </a>
</p>

加入我们的 [TestFlight](https://testflight.apple.com/join/teqJZCRm)或者[Google Play](https://play.google.com/apps/testing/com.nashaofu.shell360)测试计划，抢先体验新功能。

## 功能特性

### 🔐 安全连接

- 高级 SSH 客户端，支持密码、公钥、证书、SSH Agent 及键盘交互（Keyboard Interactive）认证方式
- 支持多因素认证（MFA）
- 支持 ED25519、RSA 和 ECDSA SSH 密钥
- 应用数据加密存储，增强安全性
- 支持跳板机连接，方便跨服务器管理

### 📁 文件管理

- 强大的 SFTP 客户端，支持文件传输
- 在 SSH 终端运行远端的 `trz` 可上传本地文件，运行 `tsz <文件>` 可下载远端文件

### 🔄 端口转发

- 本地端口转发
- 远程端口转发
- 动态端口转发（SOCKS 代理）

### 🎨 自定义主题

- 明暗主题切换支持
- 内置 6 种终端主题
- 支持自定义终端字体

### 💻 跨平台兼容

- 在 Windows、macOS、Linux、Android 和 iOS 上提供一致的体验
- 支持导入/导出应用配置，方便在不同设备之间同步设置

## 技术栈

Shell360 采用现代技术构建：

- **前端**: TypeScript, React
- **后端**: Rust
- **框架**: Tauri（用于跨平台支持）
- **SSH 实现**: 自定义 Rust SSH 插件
- **数据存储**: 加密本地存储

## 截图展示

![移动端截图](./resources/screenshots/mobile-gallary.jpg)

![平板端截图](./resources/screenshots/pad-gallary.jpg)

### 终端主题

![终端主题截图](./resources/screenshots/terminal-themes.jpg)

## 隐私政策

您的隐私对我们很重要。请查看我们的 [隐私政策](./docs/Privacy-Policy-zh_CN.md) 了解我们如何处理您的数据。

## 贡献指南

我们欢迎社区贡献！请阅读我们的 [贡献指南](./docs/CONTRIBUTING-zh_cn.md) 了解如何开始。平台和架构文档请参阅[文档中心](./docs/README.md)。

## 许可证

本项目根据 GNU 通用公共许可证 v3.0（GPLv3）的条款授权。
有关详细信息，请参阅 [LICENSE](./LICENSE) 文件。

SPDX-License-Identifier: GPL-3.0-or-later

## 关注数据

[![Star History Chart](https://api.star-history.com/svg?repos=nashaofu/shell360&type=date&legend=top-left)](https://www.star-history.com/#nashaofu/shell360&type=date&legend=top-left)
