use std::{
  collections::{HashMap, HashSet},
  fs,
  io::{self, Write},
  path::Path,
  sync::Mutex,
};

use hmac::{Hmac, KeyInit, Mac};
use russh::keys::{
  HashAlg, PublicKey,
  known_hosts::learn_known_hosts_path,
  ssh_key::known_hosts::{Entry, HostPatterns, Marker},
};
use serde::Serialize;
use sha1::Sha1;

static LOCK: Mutex<()> = Mutex::new(());

fn with_known_hosts_lock<T, E: From<io::Error>>(
  operation: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
  let _guard = LOCK
    .lock()
    .map_err(|error| io::Error::other(error.to_string()))?;
  operation()
}

pub enum UnknownKeyDecision {
  Continue,
  AddAndContinue,
}

pub fn check_server_key<E: From<io::Error> + From<russh::keys::Error>>(
  path: &Path,
  hostname: &str,
  port: u16,
  key: &PublicKey,
  decision: Option<UnknownKeyDecision>,
) -> Result<bool, E> {
  with_known_hosts_lock(|| {
    match fs::read_to_string(path) {
      Ok(current) => {
        let address = Address::plain(hostname, port);
        let mut trusted = false;
        for (line, hosts, entry) in parsed_keys(&current) {
          if let Some(marker) = entry.as_ref().and_then(Entry::marker) {
            if marker == &Marker::Revoked
              && entry.is_some_and(|entry| PublicKey::from(entry).key_data() == key.key_data())
            {
              return Err(russh::keys::Error::KeyChanged { line }.into());
            }
            continue;
          }
          if hosts.starts_with('@')
            || !hosts.split(',').any(|host| {
              host == address.token()
                || Address::parse(host).is_some_and(|entry| entry.matches_host(address.token()))
            })
          {
            continue;
          }
          let recorded = PublicKey::from(entry.ok_or_else(|| {
            io::Error::new(
              io::ErrorKind::InvalidData,
              format!("Invalid known_hosts key on line {line}"),
            )
          })?);
          if recorded.algorithm() != key.algorithm() {
            continue;
          }
          if recorded.key_data() != key.key_data() {
            return Err(russh::keys::Error::KeyChanged { line }.into());
          }
          trusted = true;
        }
        if trusted {
          return Ok(true);
        }
      }
      Err(error) if error.kind() == io::ErrorKind::NotFound => {}
      Err(error) => return Err(error.into()),
    }
    match decision {
      Some(UnknownKeyDecision::AddAndContinue) => {
        learn_known_hosts_path(hostname, port, key, path)?;
        Ok(true)
      }
      Some(UnknownKeyDecision::Continue) => Ok(true),
      None => Ok(false),
    }
  })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportEntry {
  line: usize,
  host: String,
  hostname: Option<String>,
  port: Option<u16>,
  fingerprint: Option<String>,
  status: &'static str,
}

enum Address {
  Plain {
    hostname: String,
    port: u16,
    token: String,
  },
  Hashed {
    salt: Vec<u8>,
    hash: [u8; 20],
    token: String,
  },
}

impl Address {
  fn parse(value: &str) -> Option<Self> {
    if value.starts_with("|1|") {
      return match value.parse().ok()? {
        HostPatterns::HashedName { salt, hash } if salt.len() == 20 => Some(Self::Hashed {
          salt,
          hash,
          token: value.to_owned(),
        }),
        _ => None,
      };
    }
    let (hostname, port) = if let Some(bracketed) = value.strip_prefix('[') {
      let (host, port) = bracketed.split_once("]:")?;
      (host, port.parse().ok()?)
    } else {
      (value, 22)
    };
    if port == 0
      || hostname.is_empty()
      || hostname.contains(['*', '?', '!', '|', '[', ']', '%', '/', '\\', '@', '#'])
      || (hostname.contains(':') && hostname.parse::<std::net::Ipv6Addr>().is_err())
    {
      return None;
    }
    Some(Self::plain(hostname, port))
  }

  fn plain(hostname: &str, port: u16) -> Self {
    let token = if port == 22 {
      hostname.to_owned()
    } else {
      format!("[{hostname}]:{port}")
    };
    Self::Plain {
      hostname: hostname.to_owned(),
      port,
      token,
    }
  }

  fn token(&self) -> &str {
    match self {
      Self::Plain { token, .. } | Self::Hashed { token, .. } => token,
    }
  }

  fn matches_host(&self, host: &str) -> bool {
    match self {
      Self::Plain { token, .. } => token == host,
      Self::Hashed { salt, hash, .. } => matches_host_hash(host, salt, hash),
    }
  }
}

fn matches_host_hash(host: &str, salt: &[u8], hash: &[u8; 20]) -> bool {
  Hmac::<Sha1>::new_from_slice(salt)
    .is_ok_and(|mac| mac.chain_update(host).verify_slice(hash).is_ok())
}

#[derive(Default)]
struct RecordedKeys {
  plain: HashMap<String, Vec<PublicKey>>,
  hashed: HashMap<(Vec<u8>, [u8; 20]), Vec<PublicKey>>,
}

impl RecordedKeys {
  fn insert(&mut self, address: Address, key: PublicKey) {
    match address {
      Address::Plain { token, .. } => self.plain.entry(token).or_default().push(key),
      Address::Hashed { salt, hash, .. } => self.hashed.entry((salt, hash)).or_default().push(key),
    }
  }

  fn comparison(&self, address: &Address, key: &PublicKey) -> (bool, bool) {
    let conflicts = |recorded: &PublicKey| {
      recorded.algorithm() == key.algorithm() && recorded.key_data() != key.key_data()
    };
    let (exact, mixed_conflict) = match address {
      Address::Plain { token, .. } => (
        self.plain.get(token),
        self.hashed.iter().any(|((salt, hash), keys)| {
          keys.iter().any(conflicts) && matches_host_hash(token, salt, hash)
        }),
      ),
      Address::Hashed { salt, hash, .. } => (
        self.hashed.get(&(salt.clone(), *hash)),
        self
          .plain
          .iter()
          .any(|(host, keys)| keys.iter().any(conflicts) && matches_host_hash(host, salt, hash)),
      ),
    };
    let duplicate = exact.is_some_and(|keys| {
      keys
        .iter()
        .any(|recorded| recorded.key_data() == key.key_data())
    });
    let conflict = mixed_conflict || exact.is_some_and(|keys| keys.iter().any(conflicts));
    (duplicate, conflict)
  }
}

fn parse_line(line: &str) -> Option<(&str, Option<Entry>)> {
  let mut fields = line.split_whitespace();
  let first = fields.next().filter(|field| !field.starts_with('#'))?;
  // Entry expects spaces. Normalize only the fields used for key comparison.
  let field_count = if first.starts_with('@') { 3 } else { 2 };
  let normalized = std::iter::once(first)
    .chain(fields.take(field_count))
    .collect::<Vec<_>>()
    .join(" ");
  Some((first, normalized.parse().ok()))
}

fn parsed_keys(data: &str) -> impl Iterator<Item = (usize, &str, Option<Entry>)> + '_ {
  data
    .trim_start_matches('\u{feff}')
    .lines()
    .enumerate()
    .filter_map(|(index, line)| {
      let (hosts, entry) = parse_line(line)?;
      Some((index + 1, hosts, entry))
    })
}

fn revoked_keys(data: &str) -> impl Iterator<Item = PublicKey> + '_ {
  parsed_keys(data).filter_map(|(_, _, entry)| {
    let entry = entry?;
    matches!(entry.marker(), Some(Marker::Revoked)).then(|| entry.into())
  })
}

fn replace(path: &Path, data: &str) -> io::Result<()> {
  let parent = path
    .parent()
    .ok_or_else(|| io::Error::other("Missing known_hosts directory"))?;
  let mut temp = tempfile::NamedTempFile::new_in(parent)?;
  temp.write_all(data.as_bytes())?;
  temp.as_file().sync_all()?;
  temp.persist(path).map_err(|error| error.error)?;
  Ok(())
}

pub fn merge(
  path: &Path,
  source: &str,
  commit: bool,
  selection: Option<&HashSet<String>>,
) -> io::Result<Vec<ImportEntry>> {
  let mut current = with_known_hosts_lock(|| fs::read_to_string(path))?;
  let source = source.trim_start_matches('\u{feff}');
  let revoked: HashSet<_> = revoked_keys(&current)
    .chain(revoked_keys(source))
    .map(|key| key.fingerprint(HashAlg::Sha256))
    .collect();
  let mut recorded = RecordedKeys::default();
  let mut malformed = Vec::new();
  for (_, hosts, entry) in parsed_keys(&current) {
    let addresses = hosts.split(',').filter_map(Address::parse);
    match entry {
      Some(entry) if entry.marker().is_none() => {
        let key = PublicKey::from(entry);
        for address in addresses {
          recorded.insert(address, key.clone());
        }
      }
      None if !hosts.starts_with('@') => malformed.extend(addresses),
      _ => {}
    }
  }
  let mut additions = String::new();
  let mut entries = Vec::new();
  for (index, line) in source.lines().enumerate() {
    let Some((hosts, parsed)) = parse_line(line) else {
      continue;
    };
    let key = parsed
      .filter(|entry| entry.marker().is_none())
      .map(PublicKey::from);
    let unsupported =
      hosts.contains(['*', '?', '!']) || (hosts.contains(',') && hosts.contains('|'));
    let mut seen = HashSet::new();
    for host in hosts.split(',').filter(|host| seen.insert(*host)) {
      let address = (!unsupported).then(|| Address::parse(host)).flatten();
      let (hostname, port) = match &address {
        Some(Address::Plain { hostname, port, .. }) => (Some(hostname.clone()), Some(*port)),
        _ => (None, None),
      };
      let mut entry = ImportEntry {
        line: index + 1,
        host: host.to_owned(),
        hostname,
        port,
        fingerprint: key
          .as_ref()
          .map(|key| key.fingerprint(HashAlg::Sha256).to_string()),
        status: "Unsupported host pattern or marker",
      };
      if let Some(address) = address {
        entry.status = "Invalid or unsupported public key";
        if let Some(key) = &key {
          let (duplicate, conflict) = recorded.comparison(&address, key);
          entry.status = if revoked.contains(&key.fingerprint(HashAlg::Sha256)) {
            "Revoked key"
          } else if malformed.iter().any(|record| match (&address, record) {
            (Address::Plain { token, .. }, _) => record.matches_host(token),
            (_, Address::Plain { token, .. }) => address.matches_host(token),
            (
              Address::Hashed { salt, hash, .. },
              Address::Hashed {
                salt: stored_salt,
                hash: stored_hash,
                ..
              },
            ) => salt == stored_salt && hash == stored_hash,
          }) {
            "Invalid existing key"
          } else if conflict {
            "Conflicting key"
          } else if duplicate {
            "Already trusted"
          } else if commit
            && selection.is_some_and(|ids| !ids.contains(&format!("{}:{host}", entry.line)))
          {
            "Not selected"
          } else {
            if commit {
              let encoded = key.to_openssh().map_err(io::Error::other)?;
              additions.push_str(&format!("{} {encoded}\n", address.token()));
            }
            recorded.insert(address, key.clone());
            "Ready"
          };
        }
      }
      entries.push(entry);
    }
  }
  if !additions.is_empty() {
    with_known_hosts_lock(|| {
      if fs::read_to_string(path)? != current {
        return Err(io::Error::new(
          io::ErrorKind::WouldBlock,
          "Known hosts changed during import. Retry the import.",
        ));
      }
      if !current.is_empty() && !current.ends_with('\n') {
        current.push('\n');
      }
      current.push_str(&additions);
      replace(path, &current)
    })?;
  }
  Ok(entries)
}

pub fn remove(path: &Path, line: &str) -> io::Result<()> {
  with_known_hosts_lock(|| {
    let current = fs::read_to_string(path)?;
    let remaining: String = current
      .split_inclusive('\n')
      .filter(|raw| raw.trim() != line.trim())
      .collect();
    if remaining != current {
      replace(path, &remaining)?;
    }
    Ok(())
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use russh::keys::{known_hosts::check_known_hosts_path, ssh_key::public::Ed25519PublicKey};

  #[test]
  fn malformed_matching_record_does_not_fall_back_to_first_use() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    let contents = "# known hosts\nserver.example ssh-ed25519 !!!\n";
    fs::write(&path, contents).unwrap();
    let key = PublicKey::from(Ed25519PublicKey([12; 32]));
    for decision in [
      None,
      Some(UnknownKeyDecision::Continue),
      Some(UnknownKeyDecision::AddAndContinue),
    ] {
      let error = check_server_key::<crate::SshError>(&path, "server.example", 22, &key, decision)
        .unwrap_err();
      assert!(
        error
          .to_string()
          .contains("Invalid known_hosts key on line 2")
      );
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    let source = format!("server.example {}", key.to_openssh().unwrap());
    let entries = merge(&path, &source, true, None).unwrap();
    assert_eq!(entries[0].status, "Invalid existing key");
    assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    assert!(!check_server_key::<crate::SshError>(&path, "other.example", 22, &key, None).unwrap());
  }

  #[test]
  fn large_plain_import_keeps_all_distinct_addresses() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    fs::write(&path, "").unwrap();
    let key = PublicKey::from(Ed25519PublicKey([12; 32]));
    let encoded = key.to_openssh().unwrap();
    let source: String = (0..10_000)
      .map(|index| format!("server-{index}.example {encoded}\n"))
      .collect();

    let merged = merge(&path, &source, true, None).unwrap();
    assert_eq!(merged.len(), 10_000);
    assert!(merged.iter().all(|entry| entry.status == "Ready"));
    assert!(
      merge(&path, &source, false, None)
        .unwrap()
        .iter()
        .all(|entry| entry.status == "Already trusted")
    );
  }

  #[test]
  fn import_matches_hostnames_with_the_same_case_rules_as_verification() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    let upper_key = PublicKey::from(Ed25519PublicKey([12; 32]));
    let lower_key = PublicKey::from(Ed25519PublicKey([13; 32]));
    fs::write(
      &path,
      format!("SERVER.example {}\n", upper_key.to_openssh().unwrap()),
    )
    .unwrap();
    let source = format!("server.example {}", lower_key.to_openssh().unwrap());

    let entries = merge(&path, &source, true, None).unwrap();
    assert_eq!(entries[0].status, "Ready");
    assert!(check_known_hosts_path("SERVER.example", 22, &upper_key, &path).unwrap());
    assert!(check_known_hosts_path("server.example", 22, &lower_key, &path).unwrap());
  }

  #[test]
  fn commit_imports_only_selected_hosts_even_when_another_host_becomes_ready() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    let old_key = PublicKey::from(Ed25519PublicKey([12; 32]));
    let new_key = PublicKey::from(Ed25519PublicKey([13; 32]));
    fs::write(
      &path,
      format!("conflict.example {}\n", old_key.to_openssh().unwrap()),
    )
    .unwrap();
    let source = format!(
      "selected.example,unchecked.example,conflict.example {}",
      new_key.to_openssh().unwrap()
    );
    let preview = merge(&path, &source, false, None).unwrap();
    assert_eq!(preview[2].status, "Conflicting key");

    fs::write(&path, "").unwrap();
    let selected = HashSet::from(["1:selected.example".to_owned()]);
    let entries = merge(&path, &source, true, Some(&selected)).unwrap();
    assert_eq!(entries[0].status, "Ready");
    assert_eq!(entries[1].status, "Not selected");
    assert_eq!(entries[2].status, "Not selected");
    assert!(check_known_hosts_path("selected.example", 22, &new_key, &path).unwrap());
    assert!(!check_known_hosts_path("unchecked.example", 22, &new_key, &path).unwrap());
    assert!(!check_known_hosts_path("conflict.example", 22, &new_key, &path).unwrap());
  }

  #[test]
  fn revocation_blocks_only_the_revoked_key() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    let revoked = PublicKey::from(Ed25519PublicKey([12; 32]));
    let valid = PublicKey::from(Ed25519PublicKey([13; 32]));
    let revoked_text = revoked.to_openssh().unwrap();
    fs::write(&path, format!("@revoked\told.example\t{revoked_text}\n")).unwrap();
    let source = format!(
      "old.example {revoked_text}\nnew.example {}",
      valid.to_openssh().unwrap()
    );
    let entries = merge(&path, &source, true, None).unwrap();
    assert_eq!(entries[0].status, "Revoked key");
    assert_eq!(entries[1].status, "Ready");
    assert!(
      check_server_key::<crate::SshError>(
        &path,
        "old.example",
        22,
        &revoked,
        Some(UnknownKeyDecision::Continue)
      )
      .is_err()
    );
    assert!(check_known_hosts_path("new.example", 22, &valid, &path).unwrap());
  }

  #[test]
  fn existing_tab_delimited_key_is_imported_as_already_trusted_and_verifies() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    let key = PublicKey::from(Ed25519PublicKey([12; 32]));
    let changed = PublicKey::from(Ed25519PublicKey([13; 32]));
    let encoded = key.to_openssh().unwrap();
    fs::write(&path, format!("server.example\t{encoded}\n")).unwrap();
    let entries = merge(&path, &format!("server.example {encoded}"), true, None).unwrap();
    assert_eq!(entries[0].status, "Already trusted");
    assert!(check_server_key::<crate::SshError>(&path, "server.example", 22, &key, None).unwrap());
    assert!(
      check_server_key::<crate::SshError>(
        &path,
        "server.example",
        22,
        &changed,
        Some(UnknownKeyDecision::Continue),
      )
      .is_err()
    );
  }

  #[test]
  fn imports_independently_salted_hosts_with_different_keys() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("known_hosts");
    fs::write(&path, "").unwrap();
    let mut source = String::new();
    let hosts = [("first.example", 12), ("second.example", 13)];
    for (host, byte) in hosts {
      let key = PublicKey::from(Ed25519PublicKey([byte; 32]));
      let salt = [byte; 20];
      let hash = Hmac::<Sha1>::new_from_slice(&salt)
        .unwrap()
        .chain_update(host)
        .finalize()
        .into_bytes();
      let hashed = HostPatterns::HashedName {
        salt: salt.to_vec(),
        hash: hash.into(),
      }
      .to_string();
      source.push_str(&format!("{hashed} {}\n", key.to_openssh().unwrap()));
    }
    for commit in [false, true] {
      let entries = merge(&path, &source, commit, None).unwrap();
      assert_eq!(entries.len(), hosts.len());
      assert!(entries.iter().all(|entry| entry.status == "Ready"));
    }
    for (host, byte) in hosts {
      let key = PublicKey::from(Ed25519PublicKey([byte; 32]));
      assert!(check_server_key::<crate::SshError>(&path, host, 22, &key, None).unwrap());
    }
  }

  #[test]
  fn import_round_trips_through_the_connection_verifier() {
    let directory = tempfile::tempdir().unwrap();
    let path = &directory.path().join("known_hosts");
    fs::write(path, "").unwrap();
    let key = PublicKey::from(Ed25519PublicKey([12; 32]));
    let encoded = key.to_openssh().unwrap();
    let salt = [42; 20];
    let hash = Hmac::<Sha1>::new_from_slice(&salt)
      .unwrap()
      .chain_update(b"hidden.example")
      .finalize()
      .into_bytes();
    let hashed = HostPatterns::HashedName {
      salt: salt.to_vec(),
      hash: hash.into(),
    }
    .to_string();
    let source =
      format!("alias.example,[server.example]:2200\t{encoded} comment\r\n{hashed} {encoded}\r\n");
    assert!(
      merge(path, &source, false, None)
        .unwrap()
        .iter()
        .all(|entry| entry.status == "Ready")
    );
    assert!(fs::read_to_string(path).unwrap().is_empty());
    merge(path, &source, true, None).unwrap();
    assert!(check_known_hosts_path("server.example", 2200, &key, path).unwrap());
    assert!(check_known_hosts_path("hidden.example", 22, &key, path).unwrap());
    assert!(
      merge(path, &source, true, None)
        .unwrap()
        .iter()
        .all(|entry| entry.status == "Already trusted")
    );

    let changed = PublicKey::from(Ed25519PublicKey([13; 32]));
    let conflict = format!("hidden.example {}", changed.to_openssh().unwrap());
    assert_eq!(
      merge(path, &conflict, true, None).unwrap()[0].status,
      "Conflicting key"
    );
    assert!(check_known_hosts_path("hidden.example", 22, &changed, path).is_err());
  }
}
