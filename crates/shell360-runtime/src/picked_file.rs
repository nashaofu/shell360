use std::{
  fs::File,
  io::{Read, Write},
  path::Path,
};

use jsb_core::{JsbErrorPayload, JsbHandlerError};

const CHUNK_SIZE: usize = 256 * 1024;

pub(crate) struct StagedFile(pub String);

impl Drop for StagedFile {
  fn drop(&mut self) {
    let _ = std::fs::remove_file(&self.0);
  }
}

pub(crate) enum PickedFile {
  Opening,
  Reading(File, StagedFile),
  Writing(File, StagedFile),
}

impl PickedFile {
  pub(crate) fn read(path: StagedFile) -> std::io::Result<(Self, u64)> {
    let file = File::open(Path::new(&path.0))?;
    let size = file.metadata()?.len();
    Ok((Self::Reading(file, path), size))
  }

  pub(crate) fn write(path: StagedFile) -> std::io::Result<Self> {
    let file = File::create_new(Path::new(&path.0))?;
    Ok(Self::Writing(file, path))
  }

  pub(crate) fn exchange(&mut self, data: &[u8]) -> Result<Vec<u8>, JsbHandlerError> {
    match self {
      Self::Reading(file, path) if data == [0] => {
        let mut chunk = vec![0; CHUNK_SIZE];
        let size = file.read(&mut chunk).map_err(|error| {
          log::warn!("Could not read staged file {}: {error}", path.0);
          JsbHandlerError::new("BRIDGE_IO_ERROR", "Could not read the selected file.")
        })?;
        chunk.truncate(size);
        Ok(chunk)
      }
      Self::Writing(file, _) if !data.is_empty() && data.len() <= CHUNK_SIZE => {
        file.write_all(data).map_err(|error| {
          log::warn!("Could not write staged file: {error}");
          JsbHandlerError::new("BRIDGE_IO_ERROR", "Could not stage the downloaded file.")
        })?;
        Ok(vec![0])
      }
      _ => Err(JsbHandlerError::new(
        "BRIDGE_INVALID_REQUEST",
        "Invalid file transfer frame.",
      )),
    }
  }
}

pub(crate) fn picked_file_path(params_json: &str) -> Result<String, JsbErrorPayload> {
  #[derive(serde::Deserialize)]
  struct PickedPath {
    path: String,
  }

  serde_json::from_str::<PickedPath>(params_json)
    .map(|params| params.path)
    .map_err(|error| JsbErrorPayload::new("BRIDGE_INVALID_REQUEST", error.to_string()))
}
