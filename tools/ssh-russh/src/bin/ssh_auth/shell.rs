use super::*;
use russh::ChannelId;
use sunlight_ipc::{CapabilityToken, PtyMsg, TerminalWinsize, SESSION_ENDPOINT};

#[derive(Clone, Copy)]
pub(super) struct Shell {
    sessiond: CapabilityToken,
    broker: CapabilityToken,
    master: CapabilityToken,
    id: u64,
    generation: u64,
    pub channel: ChannelId,
}

impl Shell {
    pub fn open(
        channel: ChannelId,
        proof: CapabilityToken,
        size: TerminalWinsize,
    ) -> Result<Self, Error> {
        let sessiond = sunlight_ipc::nameserver_lookup_timeout(SESSION_ENDPOINT, TIMEOUT_MS)
            .ok_or(Error::Disconnect)?;
        let broker =
            sunlight_ipc::nameserver_lookup_timeout("pty", TIMEOUT_MS).ok_or(Error::Disconnect)?;
        let reply = sunlight_ipc::ipc_call_timeout(
            sessiond,
            IpcMsg::with_label(SSH_SHELL_OPEN)
                .word(0, size.to_wire())
                .with_cap(0, proof),
            5000,
        )
        .map_err(|_| Error::Disconnect)?;
        if reply.label != REPLY || reply.word_count != 2 || reply.cap_count != 1 {
            return Err(Error::Disconnect);
        }
        Ok(Self {
            sessiond,
            broker,
            master: reply.caps[0],
            id: reply.words[0],
            generation: reply.words[1],
            channel,
        })
    }

    fn session(&self, label: u64, size: Option<TerminalWinsize>) -> Result<IpcMsg, Error> {
        let mut request = IpcMsg::with_label(label)
            .word(0, self.id)
            .word(1, self.generation);
        if let Some(size) = size {
            request = request.word(2, size.to_wire());
        }
        let reply = sunlight_ipc::ipc_call_timeout(self.sessiond, request, TIMEOUT_MS)
            .map_err(|_| Error::Disconnect)?;
        if reply.label != REPLY {
            return Err(Error::Disconnect);
        }
        Ok(reply)
    }

    fn pty(&self, label: u64, count: u64, bytes: u64) -> Result<IpcMsg, Error> {
        sunlight_ipc::ipc_call_timeout(
            self.broker,
            IpcMsg::with_label(label)
                .word(0, self.id)
                .word(1, self.generation)
                .word(2, count)
                .word(3, bytes)
                .with_cap(0, self.master),
            TIMEOUT_MS,
        )
        .map_err(|_| Error::Disconnect)
    }

    pub fn resize(&self, size: TerminalWinsize) -> Result<(), Error> {
        self.session(SSH_SHELL_RESIZE, Some(size))?;
        sunlight_ipc::debug_log(&format!(
            "[SSH2D] resize cols={} rows={}",
            size.columns, size.rows
        ));
        Ok(())
    }

    pub fn close(&self) {
        let _ = self.session(SSH_SHELL_CLOSE, None);
    }

    pub async fn write(&self, mut bytes: &[u8]) -> Result<(), Error> {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !bytes.is_empty() {
            let mut chunk = [0; 8];
            let count = bytes.len().min(8);
            let count = bytes[..count]
                .iter()
                .position(|&byte| byte == 3)
                .map_or(count, |index| index.max(1));
            chunk[..count].copy_from_slice(&bytes[..count]);
            let reply = self.pty(
                PtyMsg::WRITE_MASTER,
                count as u64,
                u64::from_le_bytes(chunk),
            )?;
            if reply.label == PtyMsg::REPLY && (1..=count as u64).contains(&reply.words[2]) {
                bytes = &bytes[reply.words[2] as usize..];
            } else if reply.words[0] == PtyMsg::ERR_WOULD_BLOCK
                && std::time::Instant::now() < deadline
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            } else {
                return Err(Error::Disconnect);
            }
        }
        Ok(())
    }

    pub async fn pump(
        &self,
        handle: &server::Handle,
        previous_cr: &mut bool,
    ) -> Result<bool, Error> {
        let mut output = Vec::with_capacity(2048);
        let mut drained = false;
        for _ in 0..128 {
            let reply = self.pty(PtyMsg::READ_MASTER, 8, 0)?;
            if reply.label == PtyMsg::ERROR
                && matches!(
                    reply.words[0],
                    PtyMsg::ERR_WOULD_BLOCK | PtyMsg::ERR_PEER_CLOSED
                )
            {
                drained = true;
                break;
            }
            if reply.label != PtyMsg::REPLY || !(1..=8).contains(&reply.words[2]) {
                return Err(Error::Disconnect);
            }
            for &byte in &reply.words[3].to_le_bytes()[..reply.words[2] as usize] {
                if byte == b'\n' && !*previous_cr {
                    output.push(b'\r');
                }
                output.push(byte);
                *previous_cr = byte == b'\r';
            }
        }
        if !output.is_empty() {
            handle
                .data(self.channel, output)
                .await
                .map_err(|_| Error::Disconnect)?;
        }
        if drained {
            let status = self.session(SSH_SHELL_STATUS, None)?.words[0];
            if status != u64::MAX {
                handle
                    .exit_status_request(self.channel, status as u32)
                    .await
                    .map_err(|_| Error::Disconnect)?;
                handle
                    .eof(self.channel)
                    .await
                    .map_err(|_| Error::Disconnect)?;
                handle
                    .close(self.channel)
                    .await
                    .map_err(|_| Error::Disconnect)?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}
