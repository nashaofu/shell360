# Desktop UI Structure

The desktop UI follows a feature-oriented structure aligned with the mobile project:

- `app`: application bootstrap, guards, layouts, router configuration.
- `atoms`: global state (Jotai atoms) for cross-cutting concerns like auth, crypto, terminal, and updates.
- `components`: reusable UI components, complex widgets, and user action flows (SSH terminal, dialogs, page primitives, etc.).
- `hooks`: custom React hooks (modal, message, import/export).
- `routes`: page-level route screens (Hosts, Keys, Settings, etc.).
- `styles`: global styles and CSS custom properties.
- `utils`: utility functions (clipboard, open URL, config constants).
- `assets`: static assets (logo, icons).

Import rules:

- Prefer the `@/` alias for cross-slice imports.
- `utils`, `hooks`, `styles`, and `assets` must not import from other slices.
- `atoms` may import from `utils` and `hooks`, but not from `components`, `routes`, or `app`.
- `components` may import from `atoms`, `utils`, `hooks`, `styles`, and `assets`.
- `routes` may import from any layer.
- `app` may import from any layer.
- Route composition belongs in `app/routes`; route screens belong in `routes`.

## Import OpenSSH files

- In **Hosts**, choose **Import SSH Config…**. Review the host aliases and fill in missing usernames. Choose each host’s authentication method or set a default for hosts without one. The importer respects the methods listed in `PreferredAuthentications` and individual authentication settings. When the config disables the agent, specifies a custom `IdentityAgent`, or sets `IdentitiesOnly yes`, the importer disables Shell360's SSH agent option. You can still select a matching saved key if public key authentication is enabled. Hosts with enabled hostname canonicalization, port forwarding rules, or a configured `RemoteCommand` start unchecked. The preview lists the skipped directives so you can verify the connection address and set up any required forwarding separately. Hosts with no supported authentication method start unchecked. The preview retains alias spelling and normalizes connection hostnames to lowercase. Use the Credential column to enter an optional per-host password or select a saved key for public key authentication. When the default authentication is Password, the optional password in Defaults applies to selected hosts that use the default. If you leave the applicable password empty, Shell360 prompts on connection. The importer applies matching `Host` defaults in file order. The importer processes `Include` directives and lists `IdentityFile` paths to help you choose a saved key. Hosts that use `HostKeyAlias`, `StrictHostKeyChecking`, `UserKnownHostsFile`, or `GlobalKnownHostsFile` start unchecked. Shell360 uses its own known hosts store and prompts on unknown server keys. If the config contains skipped Match blocks or unsupported directives, review the source and select the entries to import. For a configured proxy, select an existing jump host or explicitly choose a direct connection.
- In **Known Hosts**, choose **Import** and review the fingerprints and select the keys to trust. All importable entries are selected by default. The importer supports explicit addresses, non-default ports, and OpenSSH `|1|` hashes. It skips duplicates, detected key conflicts, wildcard rules, certificate-authority markers, and revoked public keys. The importer cannot determine whether hashes with different salts refer to the same host. If both match the connection address and contain conflicting keys, Shell360 rejects the connection.
