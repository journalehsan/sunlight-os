#![no_std]

//! Client helpers for SunBus's bounded topic event protocol.

use sunlight_ipc::{ipc_call_timeout, CapabilityToken, IpcMsg, SunBusMsg};

pub fn subscribe(bus: CapabilityToken, endpoint: CapabilityToken, topic: u64) -> bool {
    matches!(
        ipc_call_timeout(
            bus,
            IpcMsg::with_label(SunBusMsg::SUBSCRIBE)
                .word(0, topic)
                .word(1, endpoint.0),
            100,
        ),
        Ok(reply) if reply.label == SunBusMsg::ACK
    )
}

pub fn unsubscribe(bus: CapabilityToken, endpoint: CapabilityToken, topic: u64) -> bool {
    matches!(
        ipc_call_timeout(
            bus,
            IpcMsg::with_label(SunBusMsg::UNSUBSCRIBE)
                .word(0, topic)
                .word(1, endpoint.0),
            100,
        ),
        Ok(reply) if reply.label == SunBusMsg::ACK
    )
}

pub fn publish(bus: CapabilityToken, topic: u64, words: [u64; 2]) -> Option<usize> {
    let reply = ipc_call_timeout(
        bus,
        IpcMsg::with_label(SunBusMsg::PUBLISH)
            .word(0, topic)
            .word(1, words[0])
            .word(2, words[1]),
        500,
    )
    .ok()?;
    (reply.label == SunBusMsg::ACK).then_some(reply.words[0] as usize)
}
