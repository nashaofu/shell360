import { getBridgeBackend } from "./backend";

export enum BaseDirectory {
  AppLocalData = "appLocalData",
}

export type FileOptions = {
  baseDir?: BaseDirectory;
};

export type WriteFileOptions = FileOptions & {
  create?: boolean;
};

export const readPickedFile = (path: string, signal: AbortSignal) =>
  getBridgeBackend().fs.readPickedFile(path, signal);
export const writePickedFile = (
  path: string,
  bytes: Uint8Array,
  signal: AbortSignal,
) => getBridgeBackend().fs.writePickedFile(path, bytes, signal);

export const readTextFile = (path: string, opts?: FileOptions) =>
  getBridgeBackend().fs.readTextFile(path, opts);
export const writeTextFile = (
  path: string,
  contents: string,
  opts?: WriteFileOptions,
) => getBridgeBackend().fs.writeTextFile(path, contents, opts);
