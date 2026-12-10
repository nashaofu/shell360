import {
  Badge,
  Button,
  Checkbox,
  Dialog,
  Flex,
  Table,
  Text,
} from "@radix-ui/themes";
import { open } from "bridge/dialog";
import { readTextFile } from "bridge/fs";
import { importKnownHosts, type KnownHostsImportEntry } from "bridge/ssh";
import { useRef, useState } from "react";
import useMessage from "@/hooks/useMessage";
import styles from "./index.module.less";

const entryId = (entry: KnownHostsImportEntry) => `${entry.line}:${entry.host}`;

export default function ImportKnownHosts({
  refresh,
}: {
  refresh: () => Promise<unknown>;
}) {
  const [preview, setPreview] = useState<{
    path: string;
    source: string;
    entries: KnownHostsImportEntry[];
    saved: boolean;
  }>();
  const [selection, setSelection] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const message = useMessage();

  async function run(action: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await action();
    } catch (error) {
      message.error({
        message:
          typeof error === "object" && error && "message" in error
            ? String(error.message)
            : String(error),
      });
    } finally {
      running.current = false;
      setBusy(false);
    }
  }

  function chooseFile() {
    return run(async () => {
      const path = await open({ multiple: false, directory: false });
      if (typeof path !== "string") return;
      const source = await readTextFile(path);
      const entries = await importKnownHosts(source, false);
      setSelection(
        new Set(
          entries.filter((entry) => entry.status === "Ready").map(entryId),
        ),
      );
      setPreview({ path, source, entries, saved: false });
    });
  }

  function save() {
    if (!preview || preview.saved || !selection.size) return;
    return run(async () => {
      const entries = await importKnownHosts(preview.source, true, [
        ...selection,
      ]);
      const imported = entries.filter(
        (entry) => entry.status === "Ready",
      ).length;
      setPreview({ ...preview, entries, saved: true });
      await refresh();
      message.success({
        message: `Imported ${imported} · Skipped ${entries.length - imported}`,
      });
    });
  }

  const ready =
    preview?.entries.filter((entry) => entry.status === "Ready") ?? [];
  const count = preview?.saved ? ready.length : selection.size;
  return (
    <>
      <Button variant="soft" disabled={busy} onClick={chooseFile}>
        Import
      </Button>
      <Dialog.Root
        open={!!preview}
        onOpenChange={(open) => {
          if (!open && !busy) setPreview(undefined);
        }}
      >
        <Dialog.Content maxWidth="920px">
          <Dialog.Title>Import Known Hosts</Dialog.Title>
          <Dialog.Description size="2" color="gray">
            {preview?.saved
              ? "Review the results of this import."
              : "Review the fingerprints before adding these server keys to your trusted hosts."}
          </Dialog.Description>
          {preview && (
            <Flex direction="column" gap="3" my="4">
              <Flex
                className={styles.summary}
                align="center"
                justify="between"
                gap="2"
                wrap="wrap"
              >
                <Text
                  size="2"
                  weight="medium"
                  className={styles.file}
                  title={preview.path}
                >
                  {preview.path.split(/[/\\]/).pop()}
                </Text>
                <Flex gap="2" wrap="wrap">
                  <Badge color="green">
                    {count} {preview.saved ? "imported" : "selected"}
                  </Badge>
                  <Badge color="gray">
                    {preview.entries.length - count} skipped
                  </Badge>
                </Flex>
              </Flex>
              {preview.entries.length ? (
                <div
                  className={styles.entries}
                  tabIndex={0}
                  role="region"
                  aria-label="Server key preview"
                >
                  <Table.Root size="1">
                    <Table.Header className={styles.header}>
                      <Table.Row>
                        {!preview.saved && (
                          <Table.ColumnHeaderCell
                            width="2.5rem"
                            justify="center"
                          >
                            <Checkbox
                              aria-label="Select all importable server keys"
                              disabled={busy || !ready.length}
                              checked={
                                selection.size === 0
                                  ? false
                                  : selection.size === ready.length
                                    ? true
                                    : "indeterminate"
                              }
                              onCheckedChange={(checked) =>
                                setSelection(
                                  new Set(
                                    checked === true ? ready.map(entryId) : [],
                                  ),
                                )
                              }
                            />
                          </Table.ColumnHeaderCell>
                        )}
                        <Table.ColumnHeaderCell>Host</Table.ColumnHeaderCell>
                        <Table.ColumnHeaderCell>
                          Fingerprint
                        </Table.ColumnHeaderCell>
                        <Table.ColumnHeaderCell>Status</Table.ColumnHeaderCell>
                      </Table.Row>
                    </Table.Header>
                    <Table.Body>
                      {preview.entries.map((entry) => (
                        <Table.Row key={entryId(entry)}>
                          {!preview.saved && (
                            <Table.Cell justify="center">
                              <Checkbox
                                aria-label={`Import ${entry.host}, line ${entry.line}`}
                                checked={selection.has(entryId(entry))}
                                disabled={busy || entry.status !== "Ready"}
                                onCheckedChange={(checked) => {
                                  setSelection((current) => {
                                    const next = new Set(current);
                                    if (checked === true)
                                      next.add(entryId(entry));
                                    else next.delete(entryId(entry));
                                    return next;
                                  });
                                }}
                              />
                            </Table.Cell>
                          )}
                          <Table.RowHeaderCell>
                            <Text
                              as="div"
                              weight="medium"
                              className={styles.host}
                            >
                              {entry.host}
                            </Text>
                            {entry.status !== "Ready" &&
                              entry.status !== "Not selected" &&
                              entry.status !== "Already trusted" && (
                                <Text size="1" color="gray">
                                  Line {entry.line}
                                </Text>
                              )}
                          </Table.RowHeaderCell>
                          <Table.Cell className={styles.fingerprint}>
                            {entry.fingerprint ?? "—"}
                          </Table.Cell>
                          <Table.Cell>
                            <Badge
                              color={
                                entry.status === "Ready"
                                  ? "green"
                                  : entry.status === "Already trusted" ||
                                      entry.status === "Not selected"
                                    ? "gray"
                                    : "amber"
                              }
                              className={styles.status}
                            >
                              {preview.saved && entry.status === "Ready"
                                ? "Imported"
                                : entry.status}
                            </Badge>
                          </Table.Cell>
                        </Table.Row>
                      ))}
                    </Table.Body>
                  </Table.Root>
                </div>
              ) : (
                <Text
                  className={styles.empty}
                  align="center"
                  size="2"
                  color="gray"
                >
                  No server keys found in this file.
                </Text>
              )}
            </Flex>
          )}
          <Flex justify="end" gap="2" wrap="wrap">
            <Dialog.Close>
              <Button variant="soft" color="gray" disabled={busy}>
                Close
              </Button>
            </Dialog.Close>
            {!preview?.saved && (
              <Button disabled={busy || !count} onClick={save}>
                {busy ? "Importing…" : `Import (${count})`}
              </Button>
            )}
          </Flex>
        </Dialog.Content>
      </Dialog.Root>
    </>
  );
}
