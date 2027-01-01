import { useMemoizedFn, useRequest, useUnmount } from "ahooks";
import type { Host } from "bridge/data";
import { type SSHSession, SSHShell } from "bridge/ssh";
import { Buffer } from "buffer";
import { useRef, useState } from "react";
import type { FilterSession } from "trzsz-wasm";
import type { Terminal, TerminalSize } from "@/components/XTerminal";
import { oscParse } from "@/utils/osc";
import { sleep } from "@/utils/sleep";
import { xtermBinaryToBytes } from "@/utils/terminal";
import { chooseTrzszFiles, saveTrzszFile } from "@/utils/trzsz";

type ShellConnection = {
  lifetime: AbortController;
  shell?: SSHShell;
  filter?: FilterSession;
};

export interface UseShellOpts {
  session?: SSHSession;
  host?: Host;
  onClose?: () => void;
  onBefore?: () => void;
  onSuccess?: () => void;
  onError?: (error: unknown) => void;
  onCopy?: (content: string) => void;
}

export function useShell({
  session,
  host,
  onClose,
  onBefore,
  onSuccess,
  onError,
  onCopy,
}: UseShellOpts) {
  const [terminal, setTerminal] = useState<Terminal>();

  const connectionRef = useRef<ShellConnection>(null);

  const { loading, error, run, runAsync, refresh, refreshAsync } = useRequest(
    async () => {
      if (!terminal) {
        throw new Error("terminal is undefined");
      }

      if (!session) {
        throw new Error("session is undefined");
      }

      const previous = connectionRef.current;
      const lifetime = new AbortController();
      const connection: ShellConnection = { lifetime };
      connectionRef.current = connection;
      previous?.lifetime.abort();
      await previous?.shell?.close().catch(() => {});
      if (lifetime.signal.aborted) return;

      const writeToTerminal = (data: Uint8Array) => {
        if (lifetime.signal.aborted) return;
        oscParse(Buffer.from(data), { onCopy });
        terminal.write(data);
      };
      const onFilterError = (error: unknown) => {
        if (lifetime.signal.aborted) return;
        const filter = connection.filter;
        if (!filter) return;
        connection.filter = undefined;
        filter.close();
        console.error("SSH file transfer filter failed", error);
        terminal.writeln(
          "\r\ntrzsz file transfer stopped. Reconnect to enable it again.",
        );
      };
      try {
        const { createTrzszFilterSession } = await import("trzsz-wasm");
        if (lifetime.signal.aborted) return;
        connection.filter = await createTrzszFilterSession({
          signal: lifetime.signal,
          terminalColumns: terminal.cols,
          sendToRemote: async (data) => {
            lifetime.signal.throwIfAborted();
            await connection.shell?.send(data);
          },
          writeToTerminal,
          onSendFile: chooseTrzszFiles,
          onReceiveFile: saveTrzszFile,
          onError: onFilterError,
        });
      } catch (error) {
        if (lifetime.signal.aborted) return;
        console.error("Could not initialize trzsz", error);
        terminal.writeln(
          "trzsz file transfer is unavailable for this connection.",
        );
      }
      if (lifetime.signal.aborted) return;

      const shell = new SSHShell({
        session,
        onData: (data: Uint8Array) => {
          if (lifetime.signal.aborted) return;
          const filter = connection.filter;
          if (filter) {
            void filter.processRemoteOutput(data).catch(onFilterError);
          } else {
            writeToTerminal(data);
          }
        },
        onClose: () => {
          if (lifetime.signal.aborted) return;
          lifetime.abort();
          onClose?.();
        },
      });
      connection.shell = shell;
      connection.filter?.setTerminalColumns(terminal.cols);
      try {
        await shell.open({
          term: host?.terminalType,
          envs: host?.envs?.reduce<Record<string, string>>((prev, cur) => {
            const key = cur.key.trim();
            const value = cur.value.trim();
            if (!key) {
              return prev;
            }
            prev[key] = value;
            return prev;
          }, {}),
          size: {
            col: terminal.cols,
            row: terminal.rows,
            width: terminal.element?.clientWidth ?? 0,
            height: terminal.element?.clientHeight ?? 0,
          },
        });
        if (host?.startupCommand && !lifetime.signal.aborted) {
          await sleep(200);
          if (!lifetime.signal.aborted) {
            await shell.send(`${host.startupCommand}\n`);
          }
        }
      } catch (error) {
        const wasAborted = lifetime.signal.aborted;
        lifetime.abort();
        await shell.close().catch(() => {});
        if (!wasAborted) throw error;
        return;
      }

      if (lifetime.signal.aborted) {
        await shell.close().catch(() => {});
      }
    },
    {
      ready: !!terminal && !!session,
      onBefore,
      onSuccess,
      onError,
    },
  );

  const onTerminalReady = useMemoizedFn((terminal: Terminal) => {
    setTerminal(terminal);
  });

  const sendInput = useMemoizedFn(async (data: string, binary: boolean) => {
    const connection = connectionRef.current;
    if (!connection || connection.lifetime.signal.aborted) return;
    const { filter, lifetime, shell } = connection;
    try {
      if (filter && binary) {
        await filter.processTerminalBinaryInput(data);
      } else if (filter) {
        await filter.processTerminalInput(data);
      } else {
        await shell?.send(binary ? xtermBinaryToBytes(data) : data);
      }
    } catch (error) {
      if (!lifetime.signal.aborted && connection.filter === filter) {
        console.error("Could not send SSH terminal input", error);
      }
    }
  });
  const onTerminalData = useMemoizedFn((data: string) =>
    sendInput(data, false),
  );
  const onTerminalBinaryData = useMemoizedFn((data: string) =>
    sendInput(data, true),
  );
  const onTerminalResize = useMemoizedFn((size: TerminalSize) => {
    if (loading || error) {
      return;
    }

    const connection = connectionRef.current;
    if (!connection || connection.lifetime.signal.aborted) return;
    connection.filter?.setTerminalColumns(size.col);
    void connection.shell?.resize(size);
  });

  useUnmount(() => {
    const connection = connectionRef.current;
    connection?.lifetime.abort();
    void connection?.shell?.close().catch(() => {});
  });

  return {
    onTerminalReady,
    onTerminalData,
    onTerminalBinaryData,
    onTerminalResize,
    terminal,
    loading,
    error,
    run,
    runAsync,
    refresh,
    refreshAsync,
  };
}
