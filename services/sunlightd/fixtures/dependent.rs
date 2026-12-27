#![no_std]
#![no_main]

use sunlight_ipc::{CapabilityToken, IpcMsg, TzMsg};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_ipc::ProcessExit::exit(1)
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let endpoint = sunlight_ipc::endpoint_create();
    if !sunlight_ipc::nameserver_register("d2-dependent", endpoint) {
        sunlight_ipc::ProcessExit::exit(2);
    }
    let mut bound: Option<(CapabilityToken, u64)> = None;
    let mut missing = false;
    loop {
        let provider = sunlight_ipc::nameserver_lookup_timeout("d2-fixture", 100).and_then(|cap| {
            let reply = get_zone(cap)?;
            (reply.label == TzMsg::REPLY).then_some((cap, reply.words[0]))
        });
        if let Some((cap, pid)) = provider {
            if let Some((previous, old_pid)) = bound {
                if pid != old_pid {
                    if get_zone(previous).is_some() {
                        sunlight_ipc::debug_log("[SM03B1 DEP] stale capability wrongly accepted");
                        sunlight_ipc::ProcessExit::exit(3);
                    }
                    sunlight_ipc::debug_log(
                        "[SM03B1 DEP] stale capability rejected after replacement",
                    );
                }
            }
            if missing {
                sunlight_ipc::debug_log("[SM03B1 DEP] provider reply resumed");
            }
            bound = Some((cap, pid));
            missing = false;
        } else if !missing {
            sunlight_ipc::debug_log("[SM03B1 DEP] provider unavailable to live dependent");
            missing = true;
        }
        if let Some(req) = sunlight_ipc::ipc_recv_timeout(endpoint, 50) {
            let reply = if req.label == TzMsg::GET_ZONE {
                provider.map_or_else(
                    || IpcMsg::with_label(TzMsg::ERROR),
                    |(_, pid)| IpcMsg::with_label(TzMsg::REPLY).word(0, pid),
                )
            } else {
                IpcMsg::with_label(TzMsg::ERROR)
            };
            sunlight_ipc::ipc_reply(reply);
        }
    }
}

fn get_zone(cap: CapabilityToken) -> Option<IpcMsg> {
    sunlight_ipc::ipc_call_timeout(cap, IpcMsg::with_label(TzMsg::GET_ZONE), 100).ok()
}
