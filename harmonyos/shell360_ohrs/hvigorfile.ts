import { execFileSync } from "node:child_process";
import path from "node:path";
import { type HvigorPlugin, hvigor } from "@ohos/hvigor";
import { harTasks } from "@ohos/hvigor-ohos-plugin";

const crateName = "shell360_ohrs";
const crateDir = path.resolve(__dirname, "../../crates", crateName);

const nativePlugin: HvigorPlugin = {
  pluginId: "shell360-ohrs",
  apply(node) {
    hvigor.nodesEvaluated(() => {
      node.registerTask({
        name: "BuildShell360Ohrs",
        // An entry-only HAP build also consumes the local HAR's generated files.
        postDependencies: ["default@PreBuild", "entry:default@PreBuild"],
        run() {
          const options = {
            cwd: crateDir,
            stdio: "inherit",
            windowsHide: true,
          } as const;
          execFileSync(
            "ohrs",
            [
              "build",
              "--package",
              crateName,
              "--release",
              "--dist",
              path.join(__dirname, "libs"),
            ],
            options,
          );
        },
      });
    });
  },
};

export default {
  system: harTasks,
  plugins: [nativePlugin],
};
