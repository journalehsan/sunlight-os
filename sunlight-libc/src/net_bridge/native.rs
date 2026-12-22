use super::*;

#[no_mangle]
unsafe extern "C" fn sl_tcp_call(id: u64, op: u64, arg: u64, extra: u64, out: *mut u64) -> i32 {
    let result = (|| {
        if op == NetOp::WAIT {
            return match wait_any_per_interest(&[id], &[arg as u32], extra)? {
                WaitOutcome::Ready(found, bits) if found == id => Ok(bits),
                WaitOutcome::Empty => Err(errno::ETIMEDOUT),
                WaitOutcome::Gone => Err(errno::ENOTCONN),
                _ => Err(errno::EIO),
            };
        }
        let cap = net_cap().ok_or(errno::ENOTCONN)?;
        let msg = IpcMsg::with_label(op)
            .word(0, id)
            .word(1, arg)
            .word(2, extra);
        let reply = ipc_call_timeout(cap, msg, NET_CALL_TIMEOUT_MS).map_err(call_error_errno)?;
        if reply.label != op {
            return Err(errno::EIO);
        }
        let [value, status, ..] = reply.words;
        if matches!(op, NetOp::GET_SOCKNAME | NetOp::GET_PEERNAME) {
            return match reply.words[2] {
                NetStatus::OK => Ok(value | (status << 32)),
                NetStatus::NOT_CONNECTED => Err(errno::ENOTCONN),
                err => Err(status_errno(err)),
            };
        }
        match status {
            NetStatus::OK if value == 0 && matches!(op, NetOp::SOCKET | NetOp::ACCEPT) => {
                Err(errno::EIO)
            }
            NetStatus::OK => Ok(value),
            NetStatus::NOT_CONNECTED => Err(errno::ENOTCONN),
            err => Err(status_errno(err)),
        }
    })();
    match result {
        Ok(value) => {
            out.write(value);
            0
        }
        Err(code) => code,
    }
}

#[no_mangle]
unsafe extern "C" fn sl_tcp_transfer(
    id: u64,
    write: bool,
    buf: *mut u8,
    len: usize,
    cache: *mut [usize; 2],
) -> isize {
    let [address, token] = cache.replace([0; 2]);
    if buf.is_null() {
        if address != 0 {
            let _ = shm_free(CapabilityToken(token as u64));
        }
        return 0;
    }
    let (page, token) = if address == 0 {
        match shm_alloc() {
            Ok(pair) => pair,
            Err(_) => return -(errno::ENOMEM as isize),
        }
    } else {
        (address as *mut u8, CapabilityToken(token as u64))
    };
    let len = len.min(SHM_PAGE);
    let result = (|| {
        let cap = net_cap().ok_or(errno::ENOTCONN)?;
        let op = if write {
            core::ptr::copy_nonoverlapping(buf, page, len);
            NetOp::SEND_SHM
        } else {
            NetOp::RECV_SHM
        };
        let msg = IpcMsg::with_label(op)
            .word(0, id)
            .word(1, len as u64)
            .with_cap(0, token);
        let reply = ipc_call_timeout(cap, msg, NET_CALL_TIMEOUT_MS).map_err(call_error_errno)?;
        if reply.label != op {
            return Err(errno::EIO);
        }
        let count = reply.words[0] as usize;
        match reply.words[1] {
            NetStatus::EOF if !write => return Ok(0),
            NetStatus::OK if count > len || (write && count == 0) => return Err(errno::EIO),
            NetStatus::OK => {}
            NetStatus::NOT_CONNECTED => return Err(errno::ENOTCONN),
            err => return Err(status_errno(err)),
        }
        if !write {
            core::ptr::copy_nonoverlapping(page, buf, count);
        }
        Ok(count)
    })();
    match result {
        Ok(count) => {
            cache.write([page as usize, token.0 as usize]);
            count as isize
        }
        Err(code) => {
            let _ = shm_free(token);
            -(code as isize)
        }
    }
}
