use std::{
  collections::{HashMap, HashSet},
  fs::{self, File},
  io::Read,
  path::{Component, Path, PathBuf},
};

use serde::Serialize;
use ssh2_config::{
  CanonicalizeHostname, DefaultAlgorithms, ParseRule, PubkeyAuthentication, SshConfig,
};

use crate::error::{Shell360Error, Shell360Result};

const HOST_RULE_LIMIT: usize = 512;
const INCLUDE_SCAN_LIMIT: usize = 4096;
const INCLUDE_MATCH_LIMIT: usize = 8 * 1024 * 1024;
const INCLUDE_PATTERN_STAR_LIMIT: u32 = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConfigHost {
  name: String,
  hostname: String,
  port: u16,
  username: String,
  proxy: Option<String>,
  host_key_alias: Option<String>,
  skipped_host_key_options: Vec<&'static str>,
  skipped_connection_options: Vec<&'static str>,
  skipped_remote_command: bool,
  agent_restrictions: Vec<&'static str>,
  identity_files: Vec<String>,
  authentication_hint: Option<String>,
  disabled_authentication: Vec<&'static str>,
  suggested_authentication: Option<&'static str>,
}

#[tauri::command]
pub async fn read_ssh_config(path: PathBuf) -> Shell360Result<SshConfigPreview> {
  tauri::async_runtime::spawn_blocking(move || parse_file(&path))
    .await
    .map_err(Shell360Error::new)?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshConfigPreview {
  hosts: Vec<SshConfigHost>,
  skipped_match: bool,
  skipped_unknown: bool,
}

fn parse_file(path: &Path) -> Shell360Result<SshConfigPreview> {
  let mut input = ConfigInput {
    directory: tempfile::tempdir()?,
    home: dirs::home_dir(),
    active: Vec::new(),
    file_count: 0,
    remaining_bytes: 1024 * 1024,
    include_budget: IncludeBudget::default(),
    skipped_match: false,
    host_count: 0,
    alias_spellings: HashMap::new(),
  };
  let source = input.read(path)?;
  let config = SshConfig::default()
    .parse(&mut source.as_bytes(), ParseRule::ALLOW_UNKNOWN_FIELDS)
    .map_err(Shell360Error::new)?;
  let rules = config.get_hosts();
  if rules.len() > HOST_RULE_LIMIT
    || rules.iter().map(|host| host.pattern.len()).sum::<usize>() > HOST_RULE_LIMIT
  {
    return Err(Shell360Error::new("SSH config host rule limit exceeded."));
  }
  if config
    .get_hosts()
    .iter()
    .any(|host| host.criteria.is_some())
  {
    return Err(Shell360Error::new("Unsupported Match directive syntax."));
  }

  let mut seen = HashSet::new();
  let mut hosts = Vec::new();
  for host in rules {
    for clause in &host.pattern {
      let name = &clause.pattern;
      if clause.negated || name.is_empty() || name.contains(['*', '?']) || seen.contains(name) {
        continue;
      }

      let matching: Vec<_> = config.intersecting_hosts(name).collect();
      if !matching.iter().any(|matched| std::ptr::eq(*matched, host)) {
        continue;
      }
      seen.insert(name.clone());
      let params = config.query(name);
      let name = input.alias_spellings.get(name).unwrap_or(name);
      let authentication_hint = params.preferred_authentications;
      let excluded = |method: &str| {
        authentication_hint.as_deref().is_some_and(|preferred| {
          !preferred
            .split(',')
            .any(|entry| entry.trim().eq_ignore_ascii_case(method))
        })
      };
      let public_key_disabled =
        matches!(params.pubkey_authentication, Some(PubkeyAuthentication::No))
          || excluded("publickey");
      let identities_only = params.identities_only == Some(true);
      let agent_restrictions = [
        (identities_only, "IdentitiesOnly"),
        (
          params
            .identity_agent
            .as_deref()
            .is_some_and(|agent| !agent.eq_ignore_ascii_case("none")),
          "IdentityAgent",
        ),
      ]
      .into_iter()
      .filter_map(|(restricted, option)| restricted.then_some(option))
      .collect();
      let agent_disabled =
        public_key_disabled || identities_only || params.identity_agent.is_some();
      let disabled_authentication: Vec<_> = [
        (
          params.password_authentication == Some(false) || excluded("password"),
          "Password",
        ),
        (
          params.kbd_interactive_authentication == Some(false) || excluded("keyboard-interactive"),
          "KeyboardInteractive",
        ),
        (public_key_disabled, "PublicKey"),
        (agent_disabled, "Agent"),
      ]
      .into_iter()
      .filter_map(|(disabled, method)| disabled.then_some(method))
      .collect();
      let suggested_authentication = match authentication_hint.as_deref() {
        Some(value)
          if value.eq_ignore_ascii_case("password")
            && !disabled_authentication.contains(&"Password") =>
        {
          Some("Password")
        }
        Some(value)
          if value.eq_ignore_ascii_case("keyboard-interactive")
            && !disabled_authentication.contains(&"KeyboardInteractive") =>
        {
          Some("KeyboardInteractive")
        }
        _ => None,
      };
      let proxy = matching.into_iter().find_map(|host| {
        host
          .params
          .proxy_jump
          .as_ref()
          .map(|jumps| jumps.join(","))
          .or_else(|| host.params.proxy_command.clone())
      });
      let canonicalizes_hostname = matches!(
        params.canonicalize_hostname,
        Some(CanonicalizeHostname::Yes | CanonicalizeHostname::Always)
      );
      let forwards_enabled = params.clear_all_forwardings != Some(true);
      hosts.push(SshConfigHost {
        name: name.clone(),
        hostname: params
          .host_name
          .unwrap_or_else(|| name.clone())
          .replace("%h", name)
          .to_ascii_lowercase(),
        port: params.port.unwrap_or(22),
        username: params.user.unwrap_or_default(),
        proxy: proxy.filter(|value| !value.eq_ignore_ascii_case("none")),
        host_key_alias: params.host_key_alias,
        skipped_host_key_options: [
          (
            params.strict_host_key_checking.is_some(),
            "StrictHostKeyChecking",
          ),
          (params.user_known_hosts_file.is_some(), "UserKnownHostsFile"),
          (
            params.global_known_hosts_file.is_some(),
            "GlobalKnownHostsFile",
          ),
        ]
        .into_iter()
        .filter_map(|(configured, option)| configured.then_some(option))
        .collect(),
        skipped_connection_options: [
          (canonicalizes_hostname, "CanonicalizeHostname"),
          (
            forwards_enabled && !params.local_forward.is_empty(),
            "LocalForward",
          ),
          (
            forwards_enabled && !params.remote_forward.is_empty(),
            "RemoteForward",
          ),
          (
            forwards_enabled && !params.dynamic_forward.is_empty(),
            "DynamicForward",
          ),
        ]
        .into_iter()
        .filter_map(|(configured, option)| configured.then_some(option))
        .collect(),
        skipped_remote_command: params
          .remote_command
          .as_deref()
          .is_some_and(|command| !command.eq_ignore_ascii_case("none")),
        agent_restrictions,
        identity_files: params
          .identity_file
          .unwrap_or_default()
          .into_iter()
          .map(|path| path.to_string_lossy().into_owned())
          .collect(),
        authentication_hint,
        disabled_authentication,
        suggested_authentication,
      });
    }
  }

  Ok(SshConfigPreview {
    hosts,
    skipped_match: input.skipped_match,
    skipped_unknown: rules
      .iter()
      .any(|host| !host.params.ignored_fields.is_empty()),
  })
}

struct ConfigInput {
  directory: tempfile::TempDir,
  home: Option<PathBuf>,
  active: Vec<PathBuf>,
  file_count: usize,
  remaining_bytes: u64,
  include_budget: IncludeBudget,
  skipped_match: bool,
  host_count: usize,
  alias_spellings: HashMap<String, String>,
}

impl ConfigInput {
  fn read(&mut self, path: &Path) -> Shell360Result<String> {
    let canonical = path.canonicalize()?;
    if self.active.contains(&canonical) {
      return Err(Shell360Error::new(format!(
        "include cycle detected: {}",
        path.display()
      )));
    }
    if self.active.len() > 16 {
      return Err(Shell360Error::new(format!(
        "include depth limit exceeded: {}",
        path.display()
      )));
    }
    if self.file_count >= 128 {
      return Err(Shell360Error::new("SSH config file count limit exceeded."));
    }
    let metadata = canonical.metadata()?;
    if !metadata.is_file() {
      return Err(Shell360Error::new(format!(
        "Expected a regular SSH config file: {}",
        path.display()
      )));
    }
    if metadata.len() > self.remaining_bytes {
      return Err(Shell360Error::new("SSH config size limit exceeded."));
    }
    let mut source = String::new();
    File::open(&canonical)?
      .take(self.remaining_bytes + 1)
      .read_to_string(&mut source)?;
    self.remaining_bytes = self
      .remaining_bytes
      .checked_sub(source.len() as u64)
      .ok_or_else(|| Shell360Error::new("SSH config size limit exceeded."))?;
    self.file_count += 1;
    self.active.push(canonical);
    let result = self.prepare(source.trim_start_matches('\u{feff}'));
    self.active.pop();
    result
  }

  fn prepare(&mut self, source: &str) -> Shell360Result<String> {
    let mut output = String::new();
    let mut skipping_match = false;
    let mut has_proxy = false;
    for line in source.lines() {
      let (directive, args) = line
        .trim_start()
        .split_once(|ch: char| ch.is_whitespace() || ch == '=')
        .unwrap_or((line.trim(), ""));
      if directive.eq_ignore_ascii_case("match") {
        self.skipped_match = true;
        skipping_match = true;
      } else if directive.eq_ignore_ascii_case("host") {
        skipping_match = false;
        has_proxy = false;
      }
      if skipping_match {
        continue;
      }
      if directive.eq_ignore_ascii_case("host") {
        self.host_count += 1;
        if self.host_count > HOST_RULE_LIMIT {
          return Err(Shell360Error::new("SSH config host rule limit exceeded."));
        }
        let declaration = SshConfig::default()
          .default_algorithms(DefaultAlgorithms::empty())
          .parse(&mut line.as_bytes(), ParseRule::STRICT)
          .map_err(Shell360Error::new)?;
        for clause in &declaration
          .get_hosts()
          .last()
          .ok_or_else(|| Shell360Error::new("Missing SSH Host declaration."))?
          .pattern
        {
          if !clause.negated && !clause.pattern.contains(['*', '?']) {
            self
              .alias_spellings
              .entry(clause.pattern.to_ascii_lowercase())
              .or_insert_with(|| clause.pattern.clone());
          }
        }
        output.push_str(&line.to_ascii_lowercase());
        output.push('\n');
        continue;
      }
      if directive.eq_ignore_ascii_case("include") {
        self.stage_includes(args, &mut output)?;
        continue;
      }
      if directive.eq_ignore_ascii_case("proxyjump")
        || directive.eq_ignore_ascii_case("proxycommand")
      {
        if has_proxy {
          continue;
        }
        has_proxy = true;
      }
      output.push_str(line);
      output.push('\n');
    }
    Ok(output)
  }

  fn stage_includes(&mut self, args: &str, output: &mut String) -> Shell360Result<()> {
    let escaped_home = self
      .home
      .as_ref()
      .map(|home| glob::Pattern::escape(&home.to_string_lossy()));
    let mut parser = SshConfig::default();
    if let Some(home) = &escaped_home {
      parser = parser.home_dir(home);
    }
    // IdentityFile shares Include's path argument syntax and exposes the parsed paths.
    let directive = format!("IdentityFile {args}");
    let parsed = parser
      .parse(&mut directive.as_bytes(), ParseRule::STRICT)
      .map_err(Shell360Error::new)?;
    let patterns = parsed
      .query("*")
      .identity_file
      .ok_or_else(|| Shell360Error::new("Include requires a path."))?;
    for pattern in patterns {
      let pattern = if pattern.is_absolute() || pattern.to_string_lossy().starts_with('~') {
        pattern
      } else {
        let home = escaped_home
          .as_ref()
          .ok_or_else(|| Shell360Error::new("Home directory not found for relative Include."))?;
        Path::new(home).join(".ssh").join(pattern)
      };
      for path in expand_include(&pattern, &mut self.include_budget)? {
        let file = self
          .directory
          .path()
          .join(format!("{}.conf", self.file_count));
        let source = self.read(&path)?;
        fs::write(&file, source)?;
        let path = glob::Pattern::escape(&file.to_string_lossy());
        let path = path.replace('\\', "\\\\").replace('"', "\\\"");
        output.push_str(&format!("Include \"{path}\"\n"));
      }
    }
    Ok(())
  }
}

enum IncludeComponent<'a> {
  Literal(Component<'a>),
  Pattern { pattern: glob::Pattern, stars: u32 },
  Recursive,
}

struct IncludeBudget {
  scan: usize,
  match_work: usize,
}

impl Default for IncludeBudget {
  fn default() -> Self {
    Self {
      scan: INCLUDE_SCAN_LIMIT,
      match_work: INCLUDE_MATCH_LIMIT,
    }
  }
}

impl IncludeBudget {
  fn charge_scan(&mut self) -> Shell360Result<()> {
    self.scan = self
      .scan
      .checked_sub(1)
      .ok_or_else(|| Shell360Error::new("SSH config Include scan limit exceeded."))?;
    Ok(())
  }

  fn matches(&mut self, pattern: &glob::Pattern, stars: u32, name: &str) -> Shell360Result<bool> {
    // Each star can retry at every filename position in glob's backtracking matcher.
    let cost = (name.len() + 1)
      .saturating_pow(stars)
      .saturating_mul(pattern.as_str().len() + 1);
    self.match_work = self
      .match_work
      .checked_sub(cost)
      .ok_or_else(|| Shell360Error::new("SSH config Include match limit exceeded."))?;
    Ok(pattern.matches(name))
  }
}

fn expand_include(pattern: &Path, budget: &mut IncludeBudget) -> Shell360Result<Vec<PathBuf>> {
  let mut components = Vec::new();
  for component in pattern.components() {
    if let Component::Normal(value) = component {
      let value = value.to_string_lossy();
      if value == "**" {
        if !matches!(components.last(), Some(IncludeComponent::Recursive)) {
          components.push(IncludeComponent::Recursive);
        }
        continue;
      }
      if value.contains(['*', '?', '[', ']']) {
        let stars = value.bytes().filter(|byte| *byte == b'*').count();
        if stars > INCLUDE_PATTERN_STAR_LIMIT as usize {
          return Err(Shell360Error::new(
            "SSH config Include pattern is too complex.",
          ));
        }
        components.push(IncludeComponent::Pattern {
          pattern: glob::Pattern::new(&value).map_err(Shell360Error::new)?,
          stars: stars as u32,
        });
        continue;
      }
    }
    components.push(IncludeComponent::Literal(component));
  }

  let directory_only = pattern.to_string_lossy().ends_with(std::path::is_separator)
    || matches!(components.last(), Some(IncludeComponent::Recursive));
  let mut matches = Vec::new();
  let mut pending = vec![(PathBuf::new(), 0)];
  while let Some((path, index)) = pending.pop() {
    budget.charge_scan()?;
    match components.get(index) {
      Some(IncludeComponent::Literal(component)) => {
        pending.push((path.join(component.as_os_str()), index + 1));
      }
      Some(component) => {
        let directory = if path.as_os_str().is_empty() {
          Path::new(".")
        } else {
          &path
        };
        let entries = match fs::read_dir(directory) {
          Ok(entries) => entries,
          Err(error)
            if matches!(
              error.kind(),
              std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
          {
            continue
          }
          Err(error) => return Err(error.into()),
        };
        for entry in entries {
          budget.charge_scan()?;
          let entry = entry?;
          match component {
            IncludeComponent::Pattern { pattern, stars } => {
              let name = entry.file_name();
              let Some(text) = name.to_str() else {
                continue;
              };
              if budget.matches(pattern, *stars, text)? {
                pending.push((path.join(name), index + 1));
              }
            }
            IncludeComponent::Recursive if entry.file_type()?.is_dir() => {
              pending.push((path.join(entry.file_name()), index));
            }
            _ => {}
          }
        }
        if matches!(component, IncludeComponent::Recursive) {
          pending.push((path, index + 1));
        }
      }
      None => match path.symlink_metadata() {
        Ok(_) if !directory_only || path.is_dir() => matches.push(path),
        Ok(_) => {}
        Err(error)
          if matches!(
            error.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
          ) => {}
        Err(error) => return Err(error.into()),
      },
    }
  }
  matches.sort();
  matches.dedup();
  Ok(matches)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normalizes_connection_hostnames_and_preserves_alias_spelling() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      "Host PROD\nHost Alias\n  HostName TeSt.Example\nHost Templated\n  HostName %h.EXAMPLE\n",
    )?;
    let preview = parse_file(&root)?;
    let hosts: Vec<_> = preview
      .hosts
      .iter()
      .map(|host| (host.name.as_str(), host.hostname.as_str()))
      .collect();
    assert_eq!(
      hosts,
      [
        ("PROD", "prod"),
        ("Alias", "test.example"),
        ("Templated", "templated.example")
      ]
    );
    Ok(())
  }

  #[test]
  fn reports_disabled_authentication_per_host() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      concat!(
        "Host no-password\n  PasswordAuthentication no\n  PreferredAuthentications password\n",
        "Host no-keys\n  PubkeyAuthentication no\n  KbdInteractiveAuthentication no\n",
        "Host ordinary\n  PreferredAuthentications password\n",
        "Host *\n  PasswordAuthentication yes\n",
      ),
    )?;
    let preview = parse_file(&root)?;
    assert_eq!(
      preview.hosts[0].disabled_authentication,
      ["Password", "KeyboardInteractive", "PublicKey", "Agent"]
    );
    assert!(preview.hosts[0].suggested_authentication.is_none());
    assert_eq!(
      preview.hosts[1].disabled_authentication,
      ["KeyboardInteractive", "PublicKey", "Agent"]
    );
    assert_eq!(
      preview.hosts[2].disabled_authentication,
      ["KeyboardInteractive", "PublicKey", "Agent"]
    );
    assert_eq!(preview.hosts[2].suggested_authentication, Some("Password"));
    Ok(())
  }

  #[test]
  fn limits_preferred_methods_and_disables_agent_independently_of_public_keys() -> Shell360Result<()>
  {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      concat!(
        "Host keys-only\n  PreferredAuthentications publickey\n  PasswordAuthentication yes\n",
        "Host no-agent\n  IdentityAgent none\n",
        "Host no-shell360-method\n  PreferredAuthentications gssapi-with-mic\n",
        "Host keys-only no-agent\n  PreferredAuthentications keyboard-interactive,publickey\n",
      ),
    )?;
    let preview = parse_file(&root)?;
    assert_eq!(
      preview.hosts[0].disabled_authentication,
      ["Password", "KeyboardInteractive"]
    );
    assert_eq!(
      preview.hosts[1].disabled_authentication,
      ["Password", "Agent"]
    );
    assert_eq!(
      preview.hosts[2].disabled_authentication,
      ["Password", "KeyboardInteractive", "PublicKey", "Agent"]
    );
    Ok(())
  }

  #[test]
  fn reports_unsupported_host_key_options_for_affected_hosts() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      "Host strict\n  StrictHostKeyChecking yes\n  UserKnownHostsFile ~/.ssh/strict_hosts\n  GlobalKnownHostsFile none\nHost ordinary\n",
    )?;
    let preview = parse_file(&root)?;
    assert_eq!(
      preview.hosts[0].skipped_host_key_options,
      [
        "StrictHostKeyChecking",
        "UserKnownHostsFile",
        "GlobalKnownHostsFile"
      ]
    );
    assert!(preview.hosts[1].skipped_host_key_options.is_empty());
    Ok(())
  }

  #[test]
  fn reports_skipped_hostname_canonicalization_and_port_forwarding() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      concat!(
        "Host canon\n  HostName localhost\n  CanonicalizeHostname always\n",
        "  CanonicalDomains invalid\n  CanonicalizeFallbackLocal no\n",
        "Host forwards\n  LocalForward 15432 127.0.0.1:5432\n",
        "  RemoteForward 15433 127.0.0.1:5432\n  DynamicForward 1080\n",
        "Host plain\n  CanonicalizeHostname no\n  LocalForward 15432 127.0.0.1:5432\n",
        "  ClearAllForwardings yes\n",
      ),
    )?;
    let preview = parse_file(&root)?;
    assert_eq!(preview.hosts[0].hostname, "localhost");
    assert_eq!(
      preview.hosts[0].skipped_connection_options,
      ["CanonicalizeHostname"]
    );
    assert_eq!(
      preview.hosts[1].skipped_connection_options,
      ["LocalForward", "RemoteForward", "DynamicForward"]
    );
    assert!(preview.hosts[2].skipped_connection_options.is_empty());
    Ok(())
  }

  #[test]
  fn reports_unavailable_agent_settings_and_skipped_remote_commands() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      concat!(
        "Host work\n  IdentityAgent /tmp/work-agent.sock\n  IdentitiesOnly yes\n",
        "  IdentityFile ~/.ssh/work_ed25519\n  RemoteCommand tmux attach -t work\n",
        "Host explicit-only\n  IdentitiesOnly yes\n",
        "Host custom-agent\n  IdentityAgent /tmp/custom-agent.sock\n",
        "Host ordinary\n  IdentitiesOnly no\n  RemoteCommand none\n",
      ),
    )?;
    let preview = parse_file(&root)?;
    assert_eq!(
      preview.hosts[0].agent_restrictions,
      ["IdentitiesOnly", "IdentityAgent"]
    );
    assert_eq!(preview.hosts[0].disabled_authentication, ["Agent"]);
    assert_eq!(preview.hosts[0].identity_files.len(), 1);
    assert!(preview.hosts[0].skipped_remote_command);
    assert_eq!(preview.hosts[1].agent_restrictions, ["IdentitiesOnly"]);
    assert_eq!(preview.hosts[1].disabled_authentication, ["Agent"]);
    assert_eq!(preview.hosts[2].agent_restrictions, ["IdentityAgent"]);
    assert_eq!(preview.hosts[2].disabled_authentication, ["Agent"]);
    assert!(preview.hosts[3].agent_restrictions.is_empty());
    assert!(preview.hosts[3].disabled_authentication.is_empty());
    assert!(!preview.hosts[3].skipped_remote_command);
    Ok(())
  }

  #[test]
  fn reports_host_key_alias_for_affected_hosts() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      "Host blue\n  HostName shared.example\nHost green\n  HostName shared.example\nHost b*\n  HostKeyAlias prod-blue\n",
    )?;
    let preview = parse_file(&root)?;
    assert_eq!(
      preview.hosts[0].host_key_alias.as_deref(),
      Some("prod-blue")
    );
    assert!(preview.hosts[1].host_key_alias.is_none());
    Ok(())
  }

  #[test]
  fn bounds_recursive_globs_even_without_matches() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let configs = dir.path().join("nested");
    fs::create_dir(&configs)?;
    for index in 0..16 {
      fs::write(configs.join(format!("{index}.txt")), "")?;
    }
    let pattern = dir.path().join("**").join("*.conf");
    let mut budget = IncludeBudget {
      scan: pattern.components().count() + 8,
      ..IncludeBudget::default()
    };
    assert!(
      matches!(expand_include(&pattern, &mut budget), Err(error) if error.to_string().contains("scan limit"))
    );

    let mut budget = IncludeBudget::default();
    assert!(expand_include(&pattern, &mut budget)?.is_empty());
    assert!(budget.scan < INCLUDE_SCAN_LIMIT);
    let child = configs.join("child.conf");
    fs::write(&child, "Host child\n")?;
    assert_eq!(expand_include(&pattern, &mut budget)?, vec![child]);
    Ok(())
  }

  #[test]
  fn bounds_wildcard_backtracking_on_long_nonmatching_names() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join(format!("{}.conf", "a".repeat(160))), "")?;
    let mut budget = IncludeBudget::default();

    let complex = dir.path().join("*a*a*a*aZ.conf");
    assert!(
      matches!(expand_include(&complex, &mut budget), Err(error) if error.to_string().contains("pattern is too complex"))
    );
    let expensive = dir.path().join("*a*a*aZ.conf");
    assert!(
      matches!(expand_include(&expensive, &mut budget), Err(error) if error.to_string().contains("match limit"))
    );
    let ordinary = dir.path().join("*.conf");
    assert_eq!(expand_include(&ordinary, &mut budget)?.len(), 1);
    Ok(())
  }

  #[test]
  fn merges_case_variants_and_reports_unknown_options() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      "Host PROD\n  User deploy\n  UnrecognizedOption yes\nHost prod\n  HostName prod.example\n",
    )?;
    let preview = parse_file(&root)?;
    assert!(preview.skipped_unknown);
    assert_eq!(preview.hosts.len(), 1);
    assert_eq!(preview.hosts[0].name, "PROD");
    assert_eq!(preview.hosts[0].username, "deploy");
    assert_eq!(preview.hosts[0].hostname, "prod.example");
    Ok(())
  }

  #[test]
  fn rejects_excess_host_rules_and_patterns() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("config");
    fs::write(&root, "Host entry\n".repeat(HOST_RULE_LIMIT + 1))?;
    assert!(
      matches!(parse_file(&root), Err(error) if error.to_string().contains("host rule limit"))
    );
    fs::write(
      &root,
      format!("Host {}\n", "entry ".repeat(HOST_RULE_LIMIT + 1)),
    )?;
    assert!(
      matches!(parse_file(&root), Err(error) if error.to_string().contains("host rule limit"))
    );
    Ok(())
  }

  #[test]
  fn command_returns_read_errors_and_can_retry() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let config = dir.path().join("config");
    assert!(tauri::async_runtime::block_on(read_ssh_config(config.clone())).is_err());
    assert!(tauri::async_runtime::block_on(read_ssh_config(dir.path().to_path_buf())).is_err());

    fs::write(&config, "Host example\n  Port invalid\n")?;
    assert!(tauri::async_runtime::block_on(read_ssh_config(config.clone())).is_err());

    fs::write(&config, "Host example\n  Port 2222\n")?;
    let preview = tauri::async_runtime::block_on(read_ssh_config(config))?;
    assert_eq!(preview.hosts[0].port, 2222);
    Ok(())
  }

  #[test]
  fn expands_quoted_globs_and_bounds_included_bytes() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let configs = dir.path().join("extra configs");
    fs::create_dir(&configs)?;
    fs::write(configs.join("b.conf"), "Host second\n")?;
    fs::write(configs.join("a.conf"), "Host first\n")?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      format!("Include \"{}\"\n", configs.join("*.conf").display()),
    )?;

    let preview = parse_file(&root)?;
    assert_eq!(preview.hosts[0].name, "first");
    assert_eq!(preview.hosts[1].name, "second");

    fs::write(configs.join("b.conf"), vec![b' '; 1024 * 1024])?;
    assert!(matches!(parse_file(&root), Err(error) if error.to_string().contains("size limit")));
    Ok(())
  }

  #[test]
  fn skips_match_in_main_and_included_configs() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let child = dir.path().join("child.conf");
    fs::write(
      &child,
      "Host child\n  HostName child.example\nMatch all\n  HostName ignored.example\nHost after-child\n",
    )?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      format!(
        "Include \"{}\"\nHost root\n  User original\nMatch all\n  User ignored\nHost after-root\n",
        child.display()
      ),
    )?;

    let preview = parse_file(&root)?;
    assert!(preview.skipped_match);
    assert_eq!(preview.hosts.len(), 4);
    assert_eq!(preview.hosts[0].hostname, "child.example");
    assert_eq!(preview.hosts[2].username, "original");
    assert_eq!(preview.hosts[3].name, "after-root");
    Ok(())
  }

  #[test]
  fn keeps_first_proxy_and_scalar_values() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let child = dir.path().join("child.conf");
    fs::write(&child, "ProxyCommand ssh -W %h:%p gateway\n")?;
    let root = dir.path().join("config");
    fs::write(
      &root,
      format!(
        concat!(
          "Host command-first\n  ProxyCommand none\n  ProxyJump bastion\n",
          "Host jump-first\n  ProxyJump bastion\n  ProxyCommand none\n",
          "Host jump-none\n  ProxyJump none\n  ProxyCommand relay\n",
          "Host included-first\n  Include \"{}\"\n  ProxyJump bastion\n",
          "  Port 2222\n  Port 2223\n  User first\n  User second\n",
          "  HostName first.example\n  HostName second.example\n",
        ),
        child.display()
      ),
    )?;

    let preview = parse_file(&root)?;
    assert_eq!(preview.hosts[0].proxy, None);
    assert_eq!(preview.hosts[1].proxy.as_deref(), Some("bastion"));
    assert_eq!(preview.hosts[2].proxy, None);
    assert_eq!(
      preview.hosts[3].proxy.as_deref(),
      Some("ssh -W %h:%p gateway")
    );
    assert_eq!(preview.hosts[3].port, 2222);
    assert_eq!(preview.hosts[3].username, "first");
    assert_eq!(preview.hosts[3].hostname, "first.example");
    Ok(())
  }

  #[test]
  fn rejects_cycles_and_deep_include_chains() -> Shell360Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("0.conf");
    fs::write(&root, format!("Include \"{}\"\n", root.display()))?;
    assert!(matches!(parse_file(&root), Err(error) if error.to_string().contains("include cycle")));

    let last = 17;
    for index in 0..last {
      let file = dir.path().join(format!("{index}.conf"));
      let next = dir.path().join(format!("{}.conf", index + 1));
      fs::write(file, format!("Include \"{}\"\n", next.display()))?;
    }
    fs::write(dir.path().join(format!("{last}.conf")), "Host last\n")?;
    assert!(matches!(parse_file(&root), Err(error) if error.to_string().contains("include depth")));
    assert_eq!(
      parse_file(&dir.path().join("1.conf"))?.hosts[0].name,
      "last"
    );
    Ok(())
  }
}
