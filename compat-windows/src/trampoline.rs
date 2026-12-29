//! The native ELF maps this stub RX before _start. ThreadSpawn leaves RSP
//! pointing at its address. RET pops it, with EAX holding the PE result.
//! No stack access, prologue, TLS or dependence on the initial RDI/RSI.
#[unsafe(naked)]
pub unsafe extern "C" fn finish() -> ! {
    core::arch::naked_asm!(
        "mov edi, eax",
        "mov eax, {exit}",
        "syscall",
        "ud2",
        exit = const sunlight_libc::sys::SYS_PROCESS_EXIT,
    )
}
