import { Badge, Button, Flex } from "@radix-ui/themes";
import { BaseDirectory, readTextFile } from "bridge/fs";
import { removeKnownHost } from "bridge/ssh";
import { type MouseEvent, useCallback, useMemo, useState } from "react";
import { getTagTone, type KnownHost, useKnownHostsStore } from "shared";
import Empty from "@/components/Empty";
import ImportKnownHosts from "@/components/ImportKnownHosts";
import ListToolbar from "@/components/ListToolbar";
import PanelTable from "@/components/PanelTable";
import { useConfirmDelete } from "@/hooks/useConfirmDelete";
import { filterByKeyword } from "@/utils/list";
import styles from "./index.module.less";

const KNOWN_HOSTS_PATH = "./known_hosts";
const KNOWN_HOSTS_BASE_DIR = BaseDirectory.AppLocalData;

function getKnownHostLabel(host: string) {
  return host.split(/[,:]/)[0] || host;
}

function getFingerprint(key: string) {
  if (key.length <= 18) {
    return key;
  }

  return `${key.slice(0, 12)}...${key.slice(-4)}`;
}

function getTagColor(tag: string) {
  switch (getTagTone(tag)) {
    case "Prod":
      return "red" as const;
    case "Staging":
      return "amber" as const;
    case "Local":
      return "green" as const;
    default:
      return "indigo" as const;
  }
}

export default function KnownHosts() {
  const [keyword, setKeyword] = useState("");
  const confirmDelete = useConfirmDelete();
  const { items, refresh, remove } = useKnownHostsStore({
    readText: useCallback(async () => {
      try {
        return await readTextFile(KNOWN_HOSTS_PATH, {
          baseDir: KNOWN_HOSTS_BASE_DIR,
        });
      } catch {
        return "";
      }
    }, []),
    removeLine: removeKnownHost,
  });

  const onDelete = useCallback(
    (event: MouseEvent<HTMLButtonElement>, knownHost: KnownHost) => {
      event.stopPropagation();

      const knownHostContent = knownHost.rawLine;
      confirmDelete({
        content: (
          <div className={styles.confirmContent}>
            Are you sure to delete the known host:
            {knownHostContent}?
          </div>
        ),
        failureMessage: "Failed to delete",
        onDelete: async () => {
          await remove(knownHost);
        },
      });
    },
    [confirmDelete, remove],
  );

  const filteredItems = useMemo(() => {
    return filterByKeyword(items, keyword, [
      (item) => item.host,
      (item) => item.type,
      (item) => item.key,
    ]);
  }, [items, keyword]);

  return (
    <div className={styles.page}>
      <ListToolbar
        title="Known Hosts"
        keyword={keyword}
        onKeywordChange={setKeyword}
        searchPlaceholder="Filter hosts..."
      >
        <ImportKnownHosts refresh={refresh} />
      </ListToolbar>
      <div className={styles.content}>
        {filteredItems.length ? (
          <PanelTable>
            <thead>
              <tr>
                <th>Hostname / IP</th>
                <th>Key Type</th>
                <th>Fingerprint</th>
                <th>Label</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {filteredItems.map((item) => (
                <tr key={item.id}>
                  <td className={styles.hostCell}>{item.host}</td>
                  <td>
                    <Badge color="indigo" size="1">
                      {item.type}
                    </Badge>
                  </td>
                  <td className={styles.fingerprintCell}>
                    {getFingerprint(item.key)}
                  </td>
                  <td>
                    <Badge color={getTagColor(item.host)} size="1">
                      {getKnownHostLabel(item.host)}
                    </Badge>
                  </td>
                  <td>
                    <Flex gap="1">
                      <Button
                        type="button"
                        color="red"
                        size="1"
                        variant="ghost"
                        className={styles.actionButton}
                        onClick={(event) => onDelete(event, item)}
                      >
                        Remove
                      </Button>
                    </Flex>
                  </td>
                </tr>
              ))}
            </tbody>
          </PanelTable>
        ) : (
          <Empty desc="There is no known hosts yet." />
        )}
      </div>
    </div>
  );
}
