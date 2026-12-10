# HarmonyOS 平台说明

HarmonyOS 宿主位于 `harmonyos/`，使用 ArkUI/ArkWeb 承载 `mobile/` 页面，并通过 N-API/FFI 接入 Rust。宿主不承载 SSH、SFTP 或 Data 业务策略。

## 环境搭建

安装 DevEco Studio 和 HarmonyOS SDK，确保 SDK 中包含 OpenHarmony Native NDK 和 HDC。使用 Node.js 24 或更高版本以及仓库指定的 pnpm 版本，在仓库根目录安装依赖。用 Rustup 添加 OpenHarmony 编译目标，再安装 `ohrs`。

```bash
pnpm install
rustup target add aarch64-unknown-linux-ohos armv7-unknown-linux-ohos x86_64-unknown-linux-ohos
cargo install ohrs --locked
```

确保 `node`、`pnpm`、`cargo` 和 `ohrs` 都能从当前终端的 PATH 找到。项目按下表定位 DevEco 工具。

| 环境变量          | 何时需要               | 取值                                                                                                           |
| ----------------- | ---------------------- | -------------------------------------------------------------------------------------------------------------- |
| `DEVECO_HOME`     | 开发和发布必需         | DevEco Studio 安装根目录，项目从其 `tools` 下定位 Hvigor 和 ohpm。macOS 上指向应用包内的 `Contents`。          |
| `DEVECO_SDK_HOME` | 开发和发布必需         | SDK 根目录，通常是 `DEVECO_HOME` 下的 `sdk`。项目从其 `default/openharmony/toolchains` 下定位 HDC。            |
| `OHOS_NDK_HOME`   | 编译 Rust 原生模块必需 | 供 `ohrs` 定位 Native NDK。使用本机 DevEco Studio 的 SDK 时，指向包含 `native` 的 `default/openharmony` 目录。 |

仓库的 [Linux CI 脚本](../../scripts/harmonyos.sh) 使用独立命令行工具安装 OpenHarmony Native SDK，将 `DEVECO_SDK_HOME` 设为 SDK 根目录，并将 `OHOS_NDK_HOME` 设为其下的 `default/openharmony`。本机 DevEco Studio 安装可按下面的目录结构设置。

Windows PowerShell 示例，按实际安装目录调整。

```powershell
$env:DEVECO_HOME = 'C:\Program Files\Huawei\DevEco Studio'
$env:DEVECO_SDK_HOME = Join-Path $env:DEVECO_HOME 'sdk'
$env:OHOS_NDK_HOME = Join-Path $env:DEVECO_SDK_HOME 'default\openharmony'
```

如果 Windows 上编译 `ring` 时 Clang 报 SDK 路径片段找不到，先把 `OHOS_NDK_HOME` 转换为短路径。若输出仍包含空格，请将变量指向不含空格的 SDK 路径。修改环境变量后，重启当前项目的 Hvigor 守护进程，使发布构建读到新值。

```powershell
$env:OHOS_NDK_HOME = cmd /d /c 'for %I in ("%OHOS_NDK_HOME%") do @echo %~sI'
Push-Location harmonyos
try {
  & (Join-Path $env:DEVECO_HOME 'tools\hvigor\bin\hvigorw.bat') --stop-daemon
} finally {
  Pop-Location
}
```

## 本地开发

从 DevEco Studio 打开 `harmonyos/` 后可直接构建。IDE 和命令行都由 Hvigor 在预构建阶段调用 `ohrs`，将原生库和类型声明直接生成到 `harmonyos/shell360_ohrs/libs/`。使用 IDE 时，请确保启动 DevEco Studio 的环境中已设置 `OHOS_NDK_HOME`，并且 `cargo` 和 `ohrs` 在 PATH 中。

在 DevEco Studio 创建模拟器，或连接已启用 USB 调试的真机。首次使用 DevEco CLI 启动模拟器时，运行 `pnpm exec devecocli emulator license` 阅读并确认许可协议。然后从仓库根目录运行 `pnpm run harmonyos:dev`，选择设备。若环境变量保存在根目录 `.env`，使用 `pnpm dotenvx pnpm run harmonyos:dev` 加载。

Debug 可使用开发服务器，设备须能访问命令打印的 WebView URL。可用 `--host` 和 `--port` 指定服务器地址和端口，端口默认是 `1421`。Release 从 HAP 加载内置 Web 资源。

## 发布构建与签名

本地在终端设置下表变量后运行 `pnpm run harmonyos:build`，也可以将变量存放在仓库根目录的 `.env` 中，通过 `pnpm dotenvx pnpm run harmonyos:build` 加载。CI 在 GitHub Actions 中配置同名 Secrets。

| 环境变量                           | 取值                               |
| ---------------------------------- | ---------------------------------- |
| `HARMONYOS_SIGNING_P12`            | `.p12` 密钥库的 Base64 内容        |
| `HARMONYOS_SIGNING_CER`            | `.cer` 签名证书的 Base64 内容      |
| `HARMONYOS_SIGNING_P7B`            | `.p7b` 发布 Profile 的 Base64 内容 |
| `HARMONYOS_SIGNING_STORE_PASSWORD` | `.p12` 密钥库密码                  |
| `HARMONYOS_SIGNING_KEY_PASSWORD`   | 密钥密码                           |

密钥别名固定为 `upload`。在 PowerShell 中，可用 `[Convert]::ToBase64String([IO.File]::ReadAllBytes((Resolve-Path './app.p12').Path))` 转换证书相关文件，替换文件名即可。请将签名材料保留在本地或 CI Secrets 中。`.csr` 仅用于申请证书。

签名脚本会临时设置 `build-profile.json5` 的 `default` 签名配置，并在构建结束后清理签名文件、恢复原配置。默认构建 APP，使用 `--target hap` 可只构建 HAP。产物输出到 `build/`。

详见 [JSB 架构](../architecture/jsb/architecture.md)、[JSB 协议](../architecture/jsb/protocol.md)和[验证状态](../architecture/jsb/README.md)。
