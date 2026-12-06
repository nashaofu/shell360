import {
  Button,
  Card,
  Checkbox,
  Dialog,
  DropdownMenu,
  Flex,
  Select,
  Table,
  Text,
  TextField,
} from "@radix-ui/themes";
import { readSshConfig, type SshConfigHost } from "bridge/core";
import {
  AuthenticationMethod,
  addHost,
  getHosts,
  type Host,
} from "bridge/data";
import { open } from "bridge/dialog";
import { Fragment, useRef, useState } from "react";
import {
  DEFAULT_TERMINAL_TYPE,
  getHostName,
  TextFieldPassword,
  useKeys,
} from "shared";
import useMessage from "@/hooks/useMessage";
import styles from "./index.module.less";

type Candidate = SshConfigHost;
type RowFields = Pick<Candidate, "name" | "hostname" | "port" | "username"> & {
  selected: boolean;
  route?: string;
  authentication?: AuthenticationMethod | "default";
  keyId?: string;
  password?: string;
};
type Row = Candidate &
  RowFields & {
    id: string;
    error?: string;
  };
type Preview = {
  file: string;
  skippedMatch: boolean;
  skippedUnknown: boolean;
  rows: Row[];
  existing: Host[];
};
const DIRECT = "direct";
const authenticationLabels = {
  [AuthenticationMethod.Password]: "Password",
  [AuthenticationMethod.PublicKey]: "Public key",
  [AuthenticationMethod.Certificate]: "Certificate",
  [AuthenticationMethod.Agent]: "SSH agent",
  [AuthenticationMethod.KeyboardInteractive]: "Keyboard interactive",
};
const authenticationChoices = [
  AuthenticationMethod.Password,
  AuthenticationMethod.PublicKey,
  AuthenticationMethod.Agent,
  AuthenticationMethod.KeyboardInteractive,
];

function conflict(row: Candidate, hosts: Host[]) {
  const named = hosts.filter(
    (host) => host.name?.toLowerCase() === row.name.trim().toLowerCase(),
  );
  if (
    named.some(
      (host) =>
        host.hostname.toLowerCase() === row.hostname.trim().toLowerCase() &&
        host.port === row.port &&
        host.username === row.username.trim(),
    )
  )
    return "Already imported";
  return named.length ? "Name already in use. Rename to import." : undefined;
}

function authenticationRestriction(
  row: Candidate,
  method?: AuthenticationMethod,
) {
  if (method && row.disabledAuthentication?.includes(method)) {
    return `${row.name || row.hostname}: ${authenticationLabels[method]} is disabled by SSH config`;
  }
}

function hasAvailableAuthentication(row: Candidate) {
  return authenticationChoices.some(
    (method) => !row.disabledAuthentication?.includes(method),
  );
}

export default function ImportSshConfig({
  refresh,
  dropdown,
}: {
  refresh: () => Promise<unknown>;
  dropdown?: boolean;
}) {
  const [preview, setPreview] = useState<Preview>();
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const [defaultUser, setDefaultUser] = useState("");
  const [defaultMethod, setDefaultMethod] = useState<AuthenticationMethod>();
  const [defaultKeyId, setDefaultKeyId] = useState("");
  const [defaultPassword, setDefaultPassword] = useState("");
  const { data: keys = [] } = useKeys();
  const message = useMessage();

  async function chooseFile() {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      const file = await open({ multiple: false, directory: false });
      if (typeof file !== "string") return;
      const [{ hosts, skippedMatch, skippedUnknown }, existing] =
        await Promise.all([readSshConfig(file), getHosts()]);
      setDefaultUser("");
      setDefaultMethod(undefined);
      setDefaultKeyId("");
      setDefaultPassword("");
      setPreview({
        file,
        skippedMatch,
        skippedUnknown,
        existing,
        rows: hosts.map((row) => {
          const error = conflict(row, existing);
          return {
            ...row,
            id: row.name,
            selected:
              !error &&
              !skippedMatch &&
              !skippedUnknown &&
              !row.hostKeyAlias &&
              !row.skippedHostKeyOptions?.length &&
              !row.skippedConnectionOptions?.length &&
              !row.skippedRemoteCommand &&
              hasAvailableAuthentication(row),
            error,
          };
        }),
      });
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

  function updateRow(
    index: number,
    changes: Partial<RowFields> & Pick<Row, "error">,
  ) {
    setPreview(
      (current) =>
        current && {
          ...current,
          rows: current.rows.map((row, rowIndex) =>
            rowIndex === index ? { ...row, ...changes } : row,
          ),
        },
    );
  }

  function rowMethod(row: Row) {
    if (row.authentication === "default") return undefined;
    const suggested = row.suggestedAuthentication;
    return (
      row.authentication ??
      (suggested ? AuthenticationMethod[suggested] : undefined)
    );
  }

  function authenticationFor(row: Row) {
    const method = rowMethod(row);
    return {
      method: method ?? defaultMethod,
      keyId: method ? row.keyId : defaultKeyId,
      password: method ? row.password : defaultPassword,
    };
  }

  function authenticationSelect(
    value: AuthenticationMethod | "default" | "none",
    label: string,
    onChange: (value: string) => void,
    isDefault = false,
    disabledMethods?: AuthenticationMethod[],
  ) {
    return (
      <Select.Root
        size="2"
        value={value}
        disabled={busy}
        onValueChange={onChange}
      >
        <Select.Trigger
          className={styles.fullWidthControl}
          aria-label={label}
        />
        <Select.Content position="popper">
          <Select.Item value={isDefault ? "none" : "default"}>
            {isDefault ? "No default" : "Use default"}
          </Select.Item>
          {authenticationChoices.map((method) => (
            <Select.Item
              key={method}
              value={method}
              disabled={disabledMethods?.includes(method)}
            >
              {authenticationLabels[method]}
            </Select.Item>
          ))}
        </Select.Content>
      </Select.Root>
    );
  }

  function savedKeyField(
    keyId: string | undefined,
    label: string,
    onChange: (keyId: string) => void,
    required: boolean,
  ) {
    const hasKey = keys.some((key) => key.id === keyId);
    if (!keys.length) {
      return (
        <Text
          size="2"
          color={required ? "amber" : "gray"}
          title="Add a key in Keys before importing with public key authentication."
        >
          No saved keys
        </Text>
      );
    }
    return (
      <Select.Root
        value={hasKey ? keyId : ""}
        disabled={busy}
        onValueChange={onChange}
      >
        <Select.Trigger
          className={styles.fullWidthControl}
          aria-label={label}
          aria-invalid={required && !hasKey}
          color={required && !hasKey ? "amber" : undefined}
          placeholder="Select a saved key"
        />
        <Select.Content position="popper">
          {keys.map((key) => (
            <Select.Item key={key.id} value={key.id}>
              <span className={styles.credentialSummary} title={key.name}>
                {key.name}
              </span>
            </Select.Item>
          ))}
        </Select.Content>
      </Select.Root>
    );
  }

  function rowCredential(row: Row, index: number) {
    const method = rowMethod(row);
    const restriction = authenticationRestriction(row, method ?? defaultMethod);
    if (restriction) {
      return (
        <Text
          as="div"
          size="2"
          color={row.selected ? "amber" : "gray"}
          className={styles.credentialSummary}
          title={restriction}
        >
          Authentication disabled
        </Text>
      );
    }
    if (method === AuthenticationMethod.Password) {
      return (
        <TextFieldPassword
          aria-label={`Password for ${row.name}`}
          placeholder="Optional password"
          value={row.password}
          disabled={busy}
          fullWidth
          onChange={(event) =>
            updateRow(index, { password: event.target.value, error: undefined })
          }
        />
      );
    }
    if (method === AuthenticationMethod.PublicKey) {
      return savedKeyField(
        row.keyId,
        `Saved key for ${row.name}`,
        (keyId) => updateRow(index, { keyId, error: undefined }),
        row.selected,
      );
    }

    let summary = "—";
    let missingKey = false;
    if (!method && defaultMethod) {
      const key = keys.find((key) => key.id === defaultKeyId);
      missingKey = defaultMethod === AuthenticationMethod.PublicKey && !key;
      summary =
        defaultMethod === AuthenticationMethod.PublicKey
          ? key
            ? `Public key · ${key.name}`
            : "Default key missing"
          : authenticationLabels[defaultMethod];
    }

    return (
      <Text
        as="div"
        size="2"
        color={row.selected && missingKey ? "amber" : "gray"}
        className={styles.credentialSummary}
        title={summary}
      >
        {summary}
      </Text>
    );
  }

  async function save() {
    if (!preview || running.current) return;
    running.current = true;
    setBusy(true);
    try {
      const existing = [...(await getHosts())];
      const remaining: Row[] = [];
      let added = 0;
      for (const row of preview.rows) {
        if (!row.selected) {
          remaining.push(row);
          continue;
        }
        const username = row.username.trim() || defaultUser.trim();
        const { method, keyId, password } = authenticationFor(row);
        const restriction = authenticationRestriction(row, method);
        if (!method || restriction) {
          remaining.push({
            ...row,
            error: restriction ?? "Select an authentication method.",
          });
          continue;
        }
        const error =
          conflict({ ...row, username }, existing) ??
          (row.route &&
          row.route !== DIRECT &&
          !existing.some((host) => host.id === row.route)
            ? "The selected jump host was removed. Choose a new route."
            : undefined);
        if (error) {
          remaining.push({
            ...row,
            error,
            selected: false,
            route: existing.some((host) => host.id === row.route)
              ? row.route
              : undefined,
          });
          continue;
        }
        try {
          existing.push(
            await addHost({
              name: row.name.trim(),
              hostname: row.hostname.trim(),
              username,
              port: row.port,
              terminalType: DEFAULT_TERMINAL_TYPE,
              authenticationMethod: method,
              password:
                method === AuthenticationMethod.Password
                  ? (password ?? "")
                  : undefined,
              jumpHostIds:
                row.route && row.route !== DIRECT ? [row.route] : undefined,
              keyId:
                method === AuthenticationMethod.PublicKey ? keyId : undefined,
            }),
          );
          added++;
        } catch (error) {
          remaining.push({ ...row, error: String(error) });
        }
      }
      const failures = remaining.filter(
        (row) => row.selected && row.error,
      ).length;
      message[failures ? "error" : "success"]({
        message: `Imported ${added} · Skipped ${remaining.length - failures} · Failed ${failures}`,
      });
      if (!remaining.length) setDefaultPassword("");
      setPreview(
        remaining.length
          ? { ...preview, rows: remaining, existing }
          : undefined,
      );
      await refresh();
    } catch (error) {
      message.error({ message: String(error) });
    } finally {
      running.current = false;
      setBusy(false);
    }
  }

  function hostFieldIssue(row: Row) {
    const label = row.name.trim() || row.hostname.trim() || "Selected host";
    if (!row.name.trim()) return `${label} needs a name`;
    if (!row.hostname.trim() || /[\s%]/.test(row.hostname.trim())) {
      return `${label} needs a valid hostname`;
    }
    if (!Number.isInteger(row.port) || row.port < 1 || row.port > 65535) {
      return `${label} needs a port from 1 to 65535`;
    }
    if (!row.username.trim() && !defaultUser.trim()) {
      return `${label} needs a username`;
    }
    if (row.proxy && !row.route) return `${label} needs a connection route`;
  }

  const selected = preview?.rows.filter((row) => row.selected) ?? [];
  let missingMethod = 0;
  let missingKey = 0;
  let fieldIssue: string | undefined;
  let restrictedAuthentication: string | undefined;
  for (const row of selected) {
    fieldIssue ??= hostFieldIssue(row);
    if (!hasAvailableAuthentication(row)) {
      restrictedAuthentication ??= `${row.name || row.hostname} has no supported authentication method`;
      continue;
    }
    const { method, keyId } = authenticationFor(row);
    if (!method) {
      missingMethod++;
    } else if (row.disabledAuthentication?.includes(method)) {
      restrictedAuthentication ??= authenticationRestriction(row, method);
    } else if (
      method === AuthenticationMethod.PublicKey &&
      !keys.some((key) => key.id === keyId)
    ) {
      missingKey++;
    }
  }
  const importIssues = [
    !selected.length && preview?.rows.length ? "Select a host to import" : "",
    fieldIssue,
    restrictedAuthentication,
    missingMethod
      ? `${missingMethod} ${missingMethod === 1 ? "host needs" : "hosts need"} an authentication method`
      : "",
    missingKey
      ? `${missingKey} ${missingKey === 1 ? "host needs" : "hosts need"} a saved key`
      : "",
  ]
    .filter(Boolean)
    .join(" · ");
  const canSave = selected.length > 0 && !importIssues;

  return (
    <>
      {dropdown ? (
        <DropdownMenu.Root>
          <DropdownMenu.Trigger>
            <Button
              variant="soft"
              disabled={busy}
              aria-label="Local Shell options"
            >
              <DropdownMenu.TriggerIcon />
            </Button>
          </DropdownMenu.Trigger>
          <DropdownMenu.Content align="end">
            <DropdownMenu.Item onSelect={chooseFile}>
              Import SSH Config…
            </DropdownMenu.Item>
          </DropdownMenu.Content>
        </DropdownMenu.Root>
      ) : (
        <Button variant="soft" onClick={chooseFile} disabled={busy}>
          Import…
        </Button>
      )}
      <Dialog.Root
        open={!!preview}
        onOpenChange={(open) => {
          if (!open && !busy) {
            setDefaultPassword("");
            setPreview(undefined);
          }
        }}
      >
        <Dialog.Content className={styles.dialog} maxWidth="1024px">
          <Dialog.Title>Import SSH Config</Dialog.Title>
          <Dialog.Description size="2">{preview?.file}</Dialog.Description>
          <Flex direction="column" gap="3" my="3">
            {preview?.skippedMatch && (
              <Text color="amber" size="2">
                Match sections were skipped. Review the settings before
                selecting hosts to import.
              </Text>
            )}
            {preview?.skippedUnknown && (
              <Text color="amber" size="2">
                Unrecognized SSH options were skipped. Review the settings
                before selecting hosts to import.
              </Text>
            )}
            <Card className={styles.defaultsCard} size="1" variant="surface">
              <div className={styles.defaults}>
                <Flex direction="column" gap="1">
                  <Text size="2" weight="bold">
                    Defaults
                  </Text>
                  <Text size="1" color="gray">
                    {defaultMethod === AuthenticationMethod.Password
                      ? "Password applies to hosts using this default"
                      : "Fill missing values"}
                  </Text>
                </Flex>
                <TextField.Root
                  aria-label="Default username"
                  value={defaultUser}
                  placeholder="Username"
                  disabled={busy}
                  onChange={(event) => setDefaultUser(event.target.value)}
                />
                {authenticationSelect(
                  defaultMethod ?? "none",
                  "Default authentication",
                  (value) => {
                    if (value !== AuthenticationMethod.Password) {
                      setDefaultPassword("");
                    }
                    setDefaultMethod(
                      value === "none"
                        ? undefined
                        : (value as AuthenticationMethod),
                    );
                  },
                  true,
                )}
                {defaultMethod === AuthenticationMethod.PublicKey &&
                  savedKeyField(
                    defaultKeyId,
                    "Default saved key",
                    setDefaultKeyId,
                    false,
                  )}
                {defaultMethod === AuthenticationMethod.Password && (
                  <TextFieldPassword
                    aria-label="Default password"
                    placeholder="Optional password"
                    value={defaultPassword}
                    disabled={busy}
                    fullWidth
                    onChange={(event) => setDefaultPassword(event.target.value)}
                  />
                )}
              </div>
            </Card>
            {preview?.rows.length ? (
              <Table.Root
                className={styles.entries}
                size="1"
                layout="fixed"
                role="region"
                aria-label="SSH config host preview"
                tabIndex={0}
              >
                <Table.Header className={styles.header}>
                  <Table.Row align="center">
                    <Table.ColumnHeaderCell
                      width="2.5rem"
                      aria-label="Import"
                    />
                    <Table.ColumnHeaderCell width="9rem">
                      Name
                    </Table.ColumnHeaderCell>
                    <Table.ColumnHeaderCell>Hostname</Table.ColumnHeaderCell>
                    <Table.ColumnHeaderCell width="4.5rem">
                      Port
                    </Table.ColumnHeaderCell>
                    <Table.ColumnHeaderCell width="var(--username-column-width)">
                      Username
                    </Table.ColumnHeaderCell>
                    <Table.ColumnHeaderCell width="var(--authentication-column-width)">
                      Authentication method
                    </Table.ColumnHeaderCell>
                    <Table.ColumnHeaderCell width="var(--credential-column-width)">
                      Credential
                    </Table.ColumnHeaderCell>
                  </Table.Row>
                </Table.Header>
                <Table.Body>
                  {preview.rows.map((row, index) => {
                    return (
                      <Fragment key={row.id}>
                        <Table.Row align="center">
                          <Table.Cell justify="center">
                            <Checkbox
                              aria-label={`Import ${row.name}`}
                              checked={row.selected}
                              disabled={busy}
                              onCheckedChange={(checked) =>
                                updateRow(index, {
                                  selected: checked === true,
                                })
                              }
                            />
                          </Table.Cell>
                          <Table.Cell>
                            <TextField.Root
                              aria-label="Name"
                              placeholder="Name"
                              value={row.name}
                              disabled={busy}
                              onChange={(event) =>
                                updateRow(index, {
                                  name: event.target.value,
                                  error: undefined,
                                })
                              }
                            />
                          </Table.Cell>
                          <Table.Cell>
                            <TextField.Root
                              aria-label="Hostname"
                              placeholder="Hostname"
                              value={row.hostname}
                              disabled={busy}
                              onChange={(event) =>
                                updateRow(index, {
                                  hostname: event.target.value,
                                  error: undefined,
                                })
                              }
                            />
                          </Table.Cell>
                          <Table.Cell>
                            <TextField.Root
                              aria-label="Port"
                              placeholder="Port"
                              type="number"
                              value={row.port || ""}
                              disabled={busy}
                              onChange={(event) =>
                                updateRow(index, {
                                  port: Number(event.target.value),
                                  error: undefined,
                                })
                              }
                            />
                          </Table.Cell>
                          <Table.Cell>
                            <TextField.Root
                              aria-label="Username"
                              placeholder={defaultUser.trim() || "Username"}
                              value={row.username}
                              disabled={busy}
                              onChange={(event) =>
                                updateRow(index, {
                                  username: event.target.value,
                                  error: undefined,
                                })
                              }
                            />
                          </Table.Cell>
                          <Table.Cell>
                            {authenticationSelect(
                              rowMethod(row) ?? "default",
                              `Authentication for ${row.name}`,
                              (value) =>
                                updateRow(index, {
                                  authentication:
                                    value as RowFields["authentication"],
                                  password:
                                    value === AuthenticationMethod.Password
                                      ? row.password
                                      : undefined,
                                  error: undefined,
                                }),
                              false,
                              row.disabledAuthentication,
                            )}
                          </Table.Cell>
                          <Table.Cell>{rowCredential(row, index)}</Table.Cell>
                        </Table.Row>
                        {(row.error ||
                          row.authenticationHint ||
                          !!row.disabledAuthentication?.length ||
                          !!row.agentRestrictions?.length ||
                          row.hostKeyAlias ||
                          !!row.skippedHostKeyOptions?.length ||
                          !!row.skippedConnectionOptions?.length ||
                          row.skippedRemoteCommand ||
                          row.identityFiles.length > 0 ||
                          row.proxy) && (
                          <Table.Row align="center">
                            <Table.Cell colSpan={7}>
                              <Flex direction="column" gap="1">
                                {row.error && (
                                  <Text color="red" size="2">
                                    {row.error}
                                  </Text>
                                )}
                                {row.hostKeyAlias && (
                                  <Text color="amber" size="2">
                                    HostKeyAlias ({row.hostKeyAlias}) will be
                                    skipped. Shell360 checks the server key
                                    against the connection hostname and port.
                                    Review this before selecting the host.
                                  </Text>
                                )}
                                {!!row.skippedHostKeyOptions?.length && (
                                  <Text color="amber" size="2">
                                    {row.skippedHostKeyOptions.join(", ")} will
                                    be skipped. Shell360 uses its own known
                                    hosts store and prompts for unknown server
                                    keys. Review this before selecting the host.
                                  </Text>
                                )}
                                {row.skippedRemoteCommand && (
                                  <Text color="amber" size="2">
                                    RemoteCommand will be skipped. Review this
                                    before importing the host.
                                  </Text>
                                )}
                                {!!row.skippedConnectionOptions?.length && (
                                  <Text color="amber" size="2">
                                    {row.skippedConnectionOptions.join(", ")}{" "}
                                    will be skipped. Review the destination and
                                    any required port forwarding before
                                    importing.
                                  </Text>
                                )}
                                {!!row.agentRestrictions?.length && (
                                  <Text color="amber" size="2">
                                    SSH agent is unavailable because Shell360
                                    cannot apply{" "}
                                    {row.agentRestrictions.join(" and ")}.
                                    Select a matching saved key or another
                                    allowed method.
                                  </Text>
                                )}
                                {!!row.disabledAuthentication?.length && (
                                  <Text color="gray" size="2">
                                    {hasAvailableAuthentication(row)
                                      ? `Disabled in SSH config: ${row.disabledAuthentication
                                          .map(
                                            (method) =>
                                              authenticationLabels[method],
                                          )
                                          .join(", ")}`
                                      : "The SSH config allows no authentication method supported by Shell360."}
                                  </Text>
                                )}
                                <Flex gap="2" align="center" wrap="wrap">
                                  {row.authenticationHint && (
                                    <Text size="1" color="gray">
                                      Preferred in SSH config:{" "}
                                      {row.authenticationHint}
                                    </Text>
                                  )}
                                </Flex>
                                {row.identityFiles.length > 0 && (
                                  <Flex direction="column" gap="1">
                                    <Text color="amber" size="2">
                                      Configured IdentityFile paths. Select a
                                      matching saved key or another login
                                      method.
                                    </Text>
                                    {row.identityFiles.map((file) => (
                                      <Text key={file} size="2">
                                        {file}
                                      </Text>
                                    ))}
                                  </Flex>
                                )}
                                {row.proxy && (
                                  <Flex gap="2" align="center" wrap="wrap">
                                    <Text color="amber" size="2">
                                      Configured proxy: {row.proxy}
                                    </Text>
                                    <Select.Root
                                      value={row.route ?? ""}
                                      disabled={busy}
                                      onValueChange={(route) =>
                                        updateRow(index, {
                                          route,
                                          error: undefined,
                                        })
                                      }
                                    >
                                      <Select.Trigger
                                        aria-label={`Jump Hosts for ${row.name}`}
                                        placeholder="Jump Hosts"
                                      />
                                      <Select.Content>
                                        <Select.Item value={DIRECT}>
                                          Connect directly
                                        </Select.Item>
                                        {preview.existing.map((host) => (
                                          <Select.Item
                                            key={host.id}
                                            value={host.id}
                                          >
                                            {getHostName(host)}
                                          </Select.Item>
                                        ))}
                                      </Select.Content>
                                    </Select.Root>
                                  </Flex>
                                )}
                              </Flex>
                            </Table.Cell>
                          </Table.Row>
                        )}
                      </Fragment>
                    );
                  })}
                </Table.Body>
              </Table.Root>
            ) : (
              <Text size="2">No explicit Host aliases found.</Text>
            )}
          </Flex>
          <Flex align="center" justify="end" gap="2" wrap="wrap">
            <Text
              as="div"
              size="2"
              color="amber"
              role="status"
              className={styles.importStatus}
            >
              {importIssues}
            </Text>
            <Dialog.Close>
              <Button variant="soft" color="gray" disabled={busy}>
                Close
              </Button>
            </Dialog.Close>
            <Button disabled={busy || !canSave} onClick={save}>
              {busy ? "Importing…" : `Import (${selected.length})`}
            </Button>
          </Flex>
        </Dialog.Content>
      </Dialog.Root>
    </>
  );
}
