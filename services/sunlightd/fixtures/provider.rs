#![no_std]
#![no_main]

use sunlight_ipc::{IpcMsg, TzMsg};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_ipc::ProcessExit::exit(1)
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    if sunlight_ipc::monotonic::sleep_for_ns(2_000_000_000).is_err() {
        sunlight_ipc::ProcessExit::exit(2);
    }
    let endpoint = sunlight_ipc::endpoint_create();
    if !sunlight_ipc::nameserver_register("d2-fixture", endpoint) {
        sunlight_ipc::ProcessExit::exit(3);
    }
    let reply = IpcMsg::with_label(TzMsg::REPLY).word(0, sunlight_ipc::getpid());
    let mut request = sunlight_ipc::ipc_recv(endpoint);
    loop {
        request = sunlight_ipc::ipc_reply_and_wait(
            endpoint,
            if request.label == TzMsg::GET_ZONE {
                reply
            } else {
                IpcMsg::with_label(TzMsg::ERROR)
            },
        );
    }
}
