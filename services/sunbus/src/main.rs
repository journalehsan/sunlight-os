#![no_std]
#![no_main]

use sunlight_ipc::{
    debug_log, endpoint_create, ipc_call_timeout, ipc_recv, ipc_reply, nameserver_register,
    CapabilityToken, IpcMsg, SunBusMsg,
};

const SUBSCRIBERS: usize = 64;
const DELIVERY_TIMEOUT_MS: u64 = 10;

#[derive(Clone, Copy)]
struct Subscription {
    topic: u64,
    endpoint: CapabilityToken,
}

impl Subscription {
    const EMPTY: Self = Self {
        topic: 0,
        endpoint: CapabilityToken(0),
    };
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    debug_log("[sunbus] panic\n");
    loop {}
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let endpoint = endpoint_create();
    if endpoint.0 == 0 || !nameserver_register(SunBusMsg::ENDPOINT, endpoint) {
        debug_log("[sunbus] endpoint registration failed\n");
        loop {}
    }
    debug_log("[sunbus] topic broker ready\n");

    let mut subscriptions = [Subscription::EMPTY; SUBSCRIBERS];
    loop {
        let message = ipc_recv(endpoint);
        let reply = match message.label {
            SunBusMsg::SUBSCRIBE => {
                let topic = message.words[0];
                let target = CapabilityToken(message.words[1]);
                if topic == 0 || target.0 == 0 {
                    IpcMsg::with_label(SunBusMsg::ERROR)
                } else if subscriptions
                    .iter()
                    .any(|entry| entry.topic == topic && entry.endpoint.0 == target.0)
                {
                    IpcMsg::with_label(SunBusMsg::ACK)
                } else if let Some(slot) =
                    subscriptions.iter_mut().find(|entry| entry.endpoint.0 == 0)
                {
                    *slot = Subscription {
                        topic,
                        endpoint: target,
                    };
                    IpcMsg::with_label(SunBusMsg::ACK)
                } else {
                    IpcMsg::with_label(SunBusMsg::ERROR)
                }
            }
            SunBusMsg::UNSUBSCRIBE => {
                let topic = message.words[0];
                let target = message.words[1];
                let mut removed = false;
                for entry in &mut subscriptions {
                    if entry.topic == topic && entry.endpoint.0 == target && target != 0 {
                        *entry = Subscription::EMPTY;
                        removed = true;
                    }
                }
                IpcMsg::with_label(if removed {
                    SunBusMsg::ACK
                } else {
                    SunBusMsg::ERROR
                })
            }
            SunBusMsg::PUBLISH => {
                let topic = message.words[0];
                if topic == 0 {
                    IpcMsg::with_label(SunBusMsg::ERROR)
                } else {
                    let mut delivered = 0u64;
                    for entry in &mut subscriptions {
                        if entry.topic != topic || entry.endpoint.0 == 0 {
                            continue;
                        }
                        let event = IpcMsg::with_label(SunBusMsg::EVENT)
                            .word(0, topic)
                            .word(1, message.words[1])
                            .word(2, message.words[2])
                            .word(3, message.badge);
                        match ipc_call_timeout(entry.endpoint, event, DELIVERY_TIMEOUT_MS) {
                            Ok(ack) if ack.label == SunBusMsg::ACK => delivered += 1,
                            _ => *entry = Subscription::EMPTY,
                        }
                    }
                    IpcMsg::with_label(SunBusMsg::ACK).word(0, delivered)
                }
            }
            _ => IpcMsg::with_label(SunBusMsg::ERROR),
        };
        ipc_reply(reply);
    }
}
