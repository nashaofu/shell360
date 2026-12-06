use std::{
  fs::{self, OpenOptions},
  io::ErrorKind,
  path::PathBuf,
};

use tauri::{AppHandle, Manager, Runtime};

use crate::error::SSHResult;

pub fn get_known_hosts_path<R: Runtime>(app_handle: &AppHandle<R>) -> SSHResult<PathBuf> {
  let app_local_data_dir = app_handle.path().app_local_data_dir()?;

  let known_hosts_path = app_local_data_dir.join("known_hosts");

  if !known_hosts_path.try_exists()? {
    fs::create_dir_all(&app_local_data_dir)?;
    match OpenOptions::new()
      .write(true)
      .create_new(true)
      .open(&known_hosts_path)
    {
      Ok(_) => {}
      Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
      Err(error) => return Err(error.into()),
    }
  }

  Ok(known_hosts_path)
}
