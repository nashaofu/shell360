# Shell360

![gallary](./resources/screenshots/gallary.jpg)

<p align="center">
  <span>English</span> | <a href="./README-zh_cn.md">简体中文</a>
</p>

<p align="center">
  Shell360 is a cross-platform SSH & SFTP client supporting Windows, macOS, Linux, Android, and iOS.
Whether it's remote development, server management, or secure file transfer, Shell360 provides you with a consistent, smooth, and secure user experience.
</p>

## Quick install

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

## Download

Download the latest version of Shell360 for your platform:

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

Join our [TestFlight](https://testflight.apple.com/join/teqJZCRm) Or [Google Play](https://play.google.com/apps/testing/com.nashaofu.shell360) testing program for early access to new features.

## Features

### 🔐 Secure Connection

- Advanced SSH client with support for password, public key, certificate, SSH Agent, and keyboard-interactive authentication methods
- Multi-factor authentication (MFA) support
- Support for ED25519, RSA, and ECDSA SSH keys
- Application data encryption for enhanced security
- Support for jump host connection, convenient cross-server management

### 📁 File Management

- Powerful SFTP client for file transfer
- Run `trz` on the SSH host to upload local files or `tsz <file>` to download a file from the terminal

### 🔄 Port Forwarding

- Local port forwarding
- Remote port forwarding
- Dynamic port forwarding (SOCKS proxy)

### 🎨 Customizable Themes

- Light and dark theme support
- 6 built-in terminal themes
- Support for custom terminal fonts

### 💻 Cross-Platform Compatibility

- Consistent experience across Windows, macOS, Linux, Android, and iOS
- Support for importing/exporting app configurations for easy synchronization between devices

## Technology Stack

Shell360 is built with modern technologies:

- **Frontend**: TypeScript, React
- **Backend**: Rust
- **Framework**: Tauri (for cross-platform support)
- **SSH Implementation**: Custom Rust SSH plugin
- **Data Storage**: Encrypted local storage

## Screenshots

![Mobile Gallery](./resources/screenshots/mobile-gallary.jpg)

![Pad Gallery](./resources/screenshots/pad-gallary.jpg)

### Terminal Themes

![Terminal Themes](./resources/screenshots/terminal-themes.jpg)

## Privacy Policy

Your privacy is important to us. Please review our [Privacy Policy](./docs/Privacy-Policy.md) to understand how we handle your data.

## Contributing

We welcome contributions from the community! Please read our [Contribution Guidelines](./docs/CONTRIBUTING.md) to get started.
See the [documentation center](./docs/README.md) for platform and architecture guides.

## License

This project is licensed under the terms of the GNU General Public License v3.0 (GPLv3).
See the [LICENSE](./LICENSE) file for details.

SPDX-License-Identifier: GPL-3.0-or-later

## Star History

[![Star History Chart](https://api.star-history.com/svg?repos=nashaofu/shell360&type=date&legend=top-left)](https://www.star-history.com/#nashaofu/shell360&type=date&legend=top-left)
