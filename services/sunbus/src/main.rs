#![no_std]
#![no_main]
use sunlight_ipc::{
    bus_peer as auth, debug_log, endpoint_create, ipc_recv, ipc_reply, nameserver_register, IpcMsg,
    ProcessExit, SunBusMsg as M,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[sunbus] panic\n");
    ProcessExit::exit(1)
}
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let ep = endpoint_create();
    if ep.0 == 0 || !nameserver_register(M::ENDPOINT, ep) {
        debug_log("[sunbus] registration failed\n");
        ProcessExit::exit(1)
    }
    let mut broker = sunbus::Broker::default();
    let mut media = sunlight_media_session::native::Registry::new(sunlight_ipc::getpid() as u32)
        .with_notifications(auth::signal);
    media.provider = auth::provider;
    media.image = auth::image;
    auth::ready();
    debug_log("[sunbus] topic broker ready\n");
    loop {
        let m = ipc_recv(ep);
        let Some(peer) = auth::observe(m.badge, auth::CALLER) else {
            ipc_reply(IpcMsg::with_label(M::ERROR));
            continue;
        };
        if peer.role == auth::MANAGER
            && m.label == sunlight_ipc::demand::COMMIT_EXIT
            && m.word_count == 0
            && m.cap_count == 0
        {
            ipc_reply(IpcMsg::with_label(sunlight_ipc::demand::OK));
            ProcessExit::exit(0);
        }
        broker.retain(|p| auth::observe(p.pid, auth::LIVE) == Some(p));
        media.retain(|p| auth::observe(p.pid, auth::LIVE) == Some(p));
        if sunlight_media_session::native::accepts(m.label) {
            ipc_reply(media.handle(peer, m));
            continue;
        }
        ipc_reply(broker.handle(peer, m, auth::active));
    }
}
