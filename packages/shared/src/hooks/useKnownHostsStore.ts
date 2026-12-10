import { useCallback, useEffect, useState } from "react";
import {
  type KnownHost,
  parseKnownHosts,
  removeKnownHostLine,
} from "@/utils/knownHosts";

type UseKnownHostsStoreOptions = { readText: () => Promise<string> } & (
  | { writeText: (data: string) => Promise<void>; removeLine?: never }
  | { removeLine: (line: string) => Promise<void>; writeText?: never }
);

export function useKnownHostsStore({
  readText,
  writeText,
  removeLine,
}: UseKnownHostsStoreOptions) {
  const [items, setItems] = useState<KnownHost[]>([]);
  const [error, setError] = useState<unknown>();

  const refresh = useCallback(async () => {
    try {
      const data = await readText();
      const knownHosts = parseKnownHosts(data);
      setItems(knownHosts);
      setError(undefined);
      return knownHosts;
    } catch (err) {
      setError(err);
      setItems([]);
      return [];
    }
  }, [readText]);

  const remove = useCallback(
    async (knownHost: KnownHost) => {
      if (removeLine) {
        await removeLine(knownHost.rawLine);
        return refresh();
      }
      const data = await readText();
      const nextData = removeKnownHostLine(data, knownHost);
      await writeText(nextData);

      const nextItems = parseKnownHosts(nextData);
      setItems(nextItems);
      return nextItems;
    },
    [readText, refresh, removeLine, writeText],
  );

  useEffect(() => {
    refresh();
  }, [refresh]);

  return {
    error,
    items,
    refresh,
    remove,
  };
}
