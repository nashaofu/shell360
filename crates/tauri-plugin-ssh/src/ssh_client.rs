use std::future::Future;

use async_trait::async_trait;
use russh::{
  Channel, ChannelId, ChannelOpenFailure,
  client::{self, ChannelOpenHandle},
  keys::{HashAlg, PublicKeyOrCertificate},
};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State, async_runtime};
use tokio::{io, net::TcpStream};

use crate::{
  SSHError,
  commands::{
    port_forwarding::{SSHPortForwarding, SSHPortForwardingId},
    session::{SSHSessionCheckServerKey, SSHSessionId, SessionIpcChannelData},
  },
  ssh_manager::SSHManager,
  utils::get_known_hosts_path,
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "type", content = "message")]
pub enum DisconnectReason {
  Server,
  Error(String),
}

pub struct SSHClient<R: Runtime> {
  app_handle: AppHandle<R>,
  ssh_session_id: SSHSessionId,
  hostname: String,
  port: u16,
  #[allow(unused)]
  jump_host_ssh_session_id: Option<SSHSessionId>,
  check_server_key: Option<SSHSessionCheckServerKey>,
}

#[async_trait]
#[allow(clippy::manual_async_fn)]
impl<R: Runtime> client::Handler for SSHClient<R> {
  type Error = SSHError;

  fn check_server_key(
    &mut self,
    server_key: &PublicKeyOrCertificate,
  ) -> impl Future<Output = Result<bool, Self::Error>> + Send {
    async {
      let PublicKeyOrCertificate::PublicKey {
        key: server_public_key,
        ..
      } = server_key
      else {
        return Ok(false);
      };
      let known_hosts_path = get_known_hosts_path(&self.app_handle)?;
      let decision = self
        .check_server_key
        .as_ref()
        .map(|decision| match decision {
          SSHSessionCheckServerKey::Continue => {
            shell360_ssh::known_hosts::UnknownKeyDecision::Continue
          }
          SSHSessionCheckServerKey::AddAndContinue => {
            shell360_ssh::known_hosts::UnknownKeyDecision::AddAndContinue
          }
        });
      if shell360_ssh::known_hosts::check_server_key::<SSHError>(
        &known_hosts_path,
        &self.hostname,
        self.port,
        server_public_key,
        decision,
      )? {
        Ok(true)
      } else {
        Err(SSHError::UnknownKey {
          algorithm: server_public_key.algorithm().to_string(),
          fingerprint: server_public_key.fingerprint(HashAlg::Sha256),
        })
      }
    }
  }

  fn data(
    &mut self,
    channel_id: ChannelId,
    data: &[u8],
    _session: &mut client::Session,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send {
    async move {
      let ssh_manager = self.ssh_manager();

      ssh_manager
        .shell_channel_data(self.ssh_session_id, channel_id, data)
        .await?;
      Ok(())
    }
  }

  fn channel_eof(
    &mut self,
    channel_id: ChannelId,
    _session: &mut client::Session,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send {
    async move {
      let ssh_manager = self.ssh_manager();

      if ssh_manager
        .shell_channel_eof(self.ssh_session_id, channel_id)
        .await?
      {
        return Ok(());
      }

      if ssh_manager
        .sftp_channel_eof(self.ssh_session_id, channel_id)
        .await?
      {
        return Ok(());
      }

      Ok(())
    }
  }

  fn channel_close(
    &mut self,
    channel_id: ChannelId,
    _session: &mut client::Session,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send {
    async move {
      let ssh_manager = self.ssh_manager();

      if ssh_manager
        .shell_channel_close(self.ssh_session_id, channel_id)
        .await?
      {
        return Ok(());
      }

      if ssh_manager
        .sftp_channel_close(self.ssh_session_id, channel_id)
        .await?
      {
        return Ok(());
      }

      Ok(())
    }
  }

  fn server_channel_open_forwarded_tcpip(
    &mut self,
    channel: Channel<client::Msg>,
    connected_address: &str,
    connected_port: u32,
    _originator_address: &str,
    _originator_port: u32,
    reply: ChannelOpenHandle,
    _session: &mut client::Session,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send {
    async move {
      let ssh_manager = self.ssh_manager();

      let addr = {
        let port_forwardings = ssh_manager.port_forwardings.lock().await;

        port_forwardings.values().find_map(|ssh_port_forwarding| {
          if let SSHPortForwarding::Remote {
            ssh_session_id,
            local_address,
            local_port,
            remote_address,
            remote_port,
            ..
          } = ssh_port_forwarding
            && self.ssh_session_id == *ssh_session_id
            && remote_address == connected_address
            && *remote_port == connected_port as u16
          {
            let addr = format!("{}:{}", local_address, local_port);
            return Some(addr);
          }
          None
        })
      };

      if let Some(addr) = addr {
        reply.accept().await;
        let mut stream = TcpStream::connect(addr).await?;
        async_runtime::spawn(async move {
          io::copy_bidirectional(&mut channel.into_stream(), &mut stream).await?;

          Ok::<(), SSHError>(())
        });

        Ok(())
      } else {
        reply
          .reject(ChannelOpenFailure::AdministrativelyProhibited)
          .await;
        Err(SSHError::Error(format!(
          "Remote port forwarding not found: {}:{}",
          connected_address, connected_port
        )))
      }
    }
  }

  fn disconnected(
    &mut self,
    reason: client::DisconnectReason<Self::Error>,
  ) -> impl Future<Output = Result<(), Self::Error>> + Send {
    async move {
      let ssh_manager = self.ssh_manager();

      let session = {
        let mut sessions = ssh_manager.sessions.lock().await;
        sessions.remove(&self.ssh_session_id)
      };

      let mut return_error = None;

      if let Some(session) = session {
        match reason {
          client::DisconnectReason::ReceivedDisconnect(_) => {
            session
              .ipc_channel
              .send(SessionIpcChannelData::Disconnect(DisconnectReason::Server))?;
          }
          client::DisconnectReason::Error(error) => {
            session.ipc_channel.send(SessionIpcChannelData::Disconnect(
              DisconnectReason::Error(error.to_string()),
            ))?;
            return_error = Some(error);
          }
        }
      }

      let mut port_forwardings = ssh_manager.port_forwardings.lock().await;
      let ids: Vec<SSHPortForwardingId> = port_forwardings
        .iter()
        .filter_map(|(id, pf)| {
          let pf_session_id = match pf {
            SSHPortForwarding::Local { ssh_session_id, .. }
            | SSHPortForwarding::Remote { ssh_session_id, .. }
            | SSHPortForwarding::Dynamic { ssh_session_id, .. } => *ssh_session_id,
          };
          if pf_session_id == self.ssh_session_id {
            Some(*id)
          } else {
            None
          }
        })
        .collect();

      for id in ids {
        if let Some(entry) = port_forwardings.remove(&id)
          && let SSHPortForwarding::Local { notify, .. } | SSHPortForwarding::Dynamic { notify, .. } =
            &entry
        {
          notify.notify_last();
        }
      }

      if let Some(error) = return_error {
        return Err(error);
      }

      Ok(())
    }
  }
}

impl<R: Runtime> SSHClient<R> {
  pub fn new(
    app_handle: AppHandle<R>,
    ssh_session_id: SSHSessionId,
    hostname: String,
    port: u16,
    jump_host_ssh_session_id: Option<SSHSessionId>,
    check_server_key: Option<SSHSessionCheckServerKey>,
  ) -> Self {
    SSHClient {
      app_handle,
      ssh_session_id,
      hostname,
      port,
      jump_host_ssh_session_id,
      check_server_key,
    }
  }

  pub fn ssh_manager(&self) -> State<'_, SSHManager<R>> {
    self.app_handle.state::<SSHManager<R>>()
  }
}
