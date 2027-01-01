import { open, save } from "bridge/dialog";
import { readPickedFile, writePickedFile } from "bridge/fs";
import type { CreateFilterOptions } from "trzsz-wasm";

export const chooseTrzszFiles: NonNullable<
  CreateFilterOptions["onSendFile"]
> = async (_allowDirectories, { signal }) => {
  signal.throwIfAborted();
  const paths = await open({ multiple: true });
  signal.throwIfAborted();
  const files = [];
  for (const path of paths ?? []) {
    files.push(await readPickedFile(path, signal));
  }
  return files;
};

export const saveTrzszFile: NonNullable<
  CreateFilterOptions["onReceiveFile"]
> = async (name, bytes, { signal }) => {
  signal.throwIfAborted();
  const baseName = name.split(/[\\/]/).pop()?.trim();
  const path = await save({
    defaultPath:
      baseName && !/^\.{1,2}$|[<>:"|?*\p{Cc}]/u.test(baseName)
        ? baseName
        : "download",
  });
  signal.throwIfAborted();
  if (path === null) return false;
  await writePickedFile(path, bytes, signal);
};
