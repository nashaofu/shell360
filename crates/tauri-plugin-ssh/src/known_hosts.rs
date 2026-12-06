use tauri::{AppHandle, Runtime};

use crate::{SSHError, SSHResult, utils::get_known_hosts_path};

#[tauri::command]
pub(crate) async fn known_hosts_import<R: Runtime>(
  app: AppHandle<R>,
  source: String,
  commit: bool,
  selection: Option<std::collections::HashSet<String>>,
) -> SSHResult<Vec<shell360_ssh::known_hosts::ImportEntry>> {
  let path = get_known_hosts_path(&app)?;
  Ok(
    tauri::async_runtime::spawn_blocking(move || {
      shell360_ssh::known_hosts::merge(&path, &source, commit, selection.as_ref())
    })
    .await
    .map_err(SSHError::new)??,
  )
}

#[tauri::command]
pub(crate) async fn known_hosts_remove<R: Runtime>(
  app: AppHandle<R>,
  line: String,
) -> SSHResult<()> {
  let path = get_known_hosts_path(&app)?;
  shell360_ssh::known_hosts::remove(&path, &line)?;
  Ok(())
}
