import { invoke } from "@tauri-apps/api/core";

export interface KnownHostsImportEntry {
  line: number;
  host: string;
  hostname: string | null;
  port: number | null;
  fingerprint: string | null;
  status: string;
}

export const importKnownHosts = (
  source: string,
  commit: boolean,
  selection?: string[],
) =>
  invoke<KnownHostsImportEntry[]>("plugin:ssh|known_hosts_import", {
    source,
    commit,
    selection,
  });

export const removeKnownHost = (line: string) =>
  invoke<void>("plugin:ssh|known_hosts_remove", { line });
