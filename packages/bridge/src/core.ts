import { getBridgeBackend } from "./backend";
import type { AuthenticationMethod } from "./data";

export type GeneratedKey = {
  privateKey: string;
  publicKey: string;
};

export type GenerateKeyOptions = {
  algorithm: {
    type: string;
    bitSize?: string | number;
    curve?: string;
  };
  passphrase?: string;
};

export const generateKey = (opts: GenerateKeyOptions) =>
  getBridgeBackend().core.generateKey(opts);
export const openUrl = (url: string) => getBridgeBackend().core.openUrl(url);
export type SshConfigHost = {
  name: string;
  hostname: string;
  port: number;
  username: string;
  proxy?: string | null;
  hostKeyAlias?: string | null;
  skippedHostKeyOptions?: string[];
  skippedConnectionOptions?: string[];
  skippedRemoteCommand?: boolean;
  agentRestrictions?: string[];
  identityFiles: string[];
  authenticationHint?: string | null;
  disabledAuthentication?: AuthenticationMethod[];
  suggestedAuthentication?: "Password" | "KeyboardInteractive" | null;
};

export type SshConfigPreview = {
  hosts: SshConfigHost[];
  skippedMatch: boolean;
  skippedUnknown: boolean;
};

export const readSshConfig = (path: string) =>
  getBridgeBackend().core.readSshConfig(path);
