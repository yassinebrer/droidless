//! Minimal Android 7 ART shared-memory adapter for Linux x86-64.
//! Only the private, single-process allocation path is supported.
#![no_std]
use core::ffi::{c_char, c_int, c_long};
unsafe extern "C" {
    fn syscall(number: c_long, ...) -> c_long;
    fn ftruncate(fd: c_int, size: i64) -> c_int;
    fn close(fd: c_int) -> c_int;
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn ashmem_create_region(_name: *const c_char, size: usize) -> c_int {
    // SAFETY: SYS_memfd_create on x86-64, static NUL-terminated name,
    // MFD_CLOEXEC. The descriptor is owned here until returned to ART.
    unsafe {
        let fd = syscall(319, c"droidless".as_ptr(), 1u32) as c_int;
        if fd < 0 {
            return -1;
        }
        if ftruncate(fd, size as i64) != 0 {
            close(fd);
            return -1;
        }
        fd
    }
}
