use super::*;
use russh::ChannelId;
use sunlight_ipc::{CapabilityToken, TerminalWinsize};

pub(super) struct Terminal {
    endpoint: CapabilityToken,
    id: u64,
    pub channel: Option<ChannelId>,
    pub allocated: bool,
    pub running: bool,
}

impl Terminal {
    pub fn new(id: u64) -> Result<Self, Error> {
        let endpoint =
            sunlight_ipc::nameserver_lookup_timeout("pty", TIMEOUT_MS).ok_or(Error::Disconnect)?;
        Ok(Self {
            endpoint,
            id,
            channel: None,
            allocated: false,
            running: false,
        })
    }

    fn call(&self, request: IpcMsg) -> Result<IpcMsg, Error> {
        let reply =
            sunlight_ipc::ipc_call_timeout(self.endpoint, request.word(0, self.id), TIMEOUT_MS)
                .map_err(|_| Error::Disconnect)?;
        if reply.label != REPLY || reply.cap_count != 0 {
            return Err(Error::Disconnect);
        }
        Ok(reply)
    }

    pub fn open(&mut self, channel: ChannelId) -> Result<(), Error> {
        self.call(IpcMsg::with_label(SSH_OPEN))?;
        self.channel = Some(channel);
        sunlight_ipc::debug_log("[SSH2C] session opened");
        Ok(())
    }

    pub fn geometry(&mut self, resize: bool, dimensions: [u32; 4]) -> Result<(), Error> {
        if self.allocated != resize {
            return Err(Error::Disconnect);
        }
        let [cols, rows, width, height] = dimensions.map(|n| u16::try_from(n).unwrap_or(u16::MAX));
        let size = TerminalWinsize::new(cols, rows, width, height);
        let label = if resize { SSH_RESIZE } else { SSH_PTY };
        if !size.is_valid()
            || self
                .call(IpcMsg::with_label(label).word(1, size.to_wire()))?
                .words[0]
                != size.to_wire()
        {
            return Err(Error::Disconnect);
        }
        self.allocated = true;
        sunlight_ipc::debug_log(&format!("[SSH2C] resize={resize} cols={cols} rows={rows}"));
        Ok(())
    }

    pub fn echo(&self, bytes: &[u8]) -> Result<Vec<u8>, Error> {
        if !self.running || bytes.len() > 256 {
            return Err(Error::Disconnect);
        }
        let mut output = Vec::new();
        for chunk in bytes.chunks(8) {
            let mut input = [0; 8];
            input[..chunk.len()].copy_from_slice(chunk);
            let reply = self.call(
                IpcMsg::with_label(SSH_DATA)
                    .word(1, u64::from_le_bytes(input))
                    .word(2, chunk.len() as u64),
            )?;
            output.extend_from_slice(&reply.words[0].to_le_bytes()[..chunk.len()]);
        }
        Ok(output)
    }

    pub fn finish(&mut self, eof: bool) -> Result<(), Error> {
        if self.id != 0 {
            let reply = self.call(IpcMsg::with_label(if eof { SSH_EOF } else { SSH_CLOSE }))?;
            self.id = 0;
            sunlight_ipc::debug_log(&format!(
                "[SSH2C] eof={eof} sessions={} ptys={}",
                reply.words[0], reply.words[1]
            ));
        }
        Ok(())
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.finish(false);
    }
}
