#[cfg(any(test, target_os = "sunlightos"))]
pub mod identity;

#[cfg(target_os = "sunlightos")]
fn secure_fill(buffer: &mut [u8]) -> bool {
    sunlight_libc::getrandom(buffer, 0) == buffer.len() as isize
}

#[cfg(target_os = "sunlightos")]
fn getrandom02_native(buffer: &mut [u8]) -> Result<(), getrandom02::Error> {
    if secure_fill(buffer) {
        Ok(())
    } else {
        Err(rng02_unavailable())
    }
}

#[cfg(target_os = "sunlightos")]
pub fn rng02_unavailable() -> getrandom02::Error {
    std::num::NonZeroU32::new(getrandom02::Error::CUSTOM_START)
        .unwrap()
        .into()
}

#[cfg(target_os = "sunlightos")]
getrandom02::register_custom_getrandom!(getrandom02_native);

#[cfg(target_os = "sunlightos")]
#[no_mangle]
static mut __stack_chk_guard: usize = 0;

#[cfg(target_os = "sunlightos")]
#[no_mangle]
extern "C" fn __stack_chk_fail() -> ! {
    unsafe { sunlight_libc::std_runtime::sl_std_exit(127) }
}

#[cfg(target_os = "sunlightos")]
pub fn init_provider_guard() -> Result<(), getrandom02::Error> {
    let mut seed = [0; size_of::<usize>()];
    getrandom02::getrandom(&mut seed)?;
    let guard = usize::from_ne_bytes(seed);
    sunlight_libc::secret_store::wipe(&mut seed);
    if guard == 0 {
        return Err(rng02_unavailable());
    }
    unsafe { std::ptr::addr_of_mut!(__stack_chk_guard).write_volatile(guard) };
    Ok(())
}

#[cfg(target_os = "sunlightos")]
#[no_mangle]
unsafe fn __getrandom_v03_custom(dest: *mut u8, len: usize) -> Result<(), getrandom04::Error> {
    if len == 0 {
        return Ok(());
    }
    unsafe { dest.write_bytes(0, len) };
    let buffer = unsafe { std::slice::from_raw_parts_mut(dest, len) };
    if secure_fill(buffer) {
        Ok(())
    } else {
        Err(getrandom04::Error::new_custom(0))
    }
}
