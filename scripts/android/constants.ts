import fs from "node:fs";
import path from "node:path";
import url from "node:url";

export const WORKSPACE_DIR = url.fileURLToPath(
  new URL("../../", import.meta.url),
);
export const ANDROID_DIR = path.join(WORKSPACE_DIR, "android");
export const ANDROID_BUILD_DIR = path.join(WORKSPACE_DIR, "build");
export const IS_WINDOWS = process.platform === "win32";
export const ANDROID_HOME = process.env.ANDROID_HOME ?? "";

const ANDROID_CLI_FULL_PATH = path.join(
  ANDROID_HOME,
  "cmdline-tools",
  "latest",
  "bin",
  IS_WINDOWS ? "android.exe" : "android",
);

export const ANDROID_CLI_PATH = fs.existsSync(ANDROID_CLI_FULL_PATH)
  ? ANDROID_CLI_FULL_PATH
  : "android";

export const ADB_PATH = path.join(
  ANDROID_HOME,
  "platform-tools",
  IS_WINDOWS ? "adb.exe" : "adb",
);

export const GRADLE_PATH = path.join(
  ANDROID_DIR,
  IS_WINDOWS ? "gradlew.bat" : "gradlew",
);

export const ANDROID_PACKAGE_NAME = "com.nashaofu.shell360";
