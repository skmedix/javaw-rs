//! Sets the DPI awareness that Java's own `javaw.exe` has in its manifest.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::Path;

const PER_MONITOR_AWARE: isize = -3;
const PER_MONITOR_AWARE_V2: isize = -4;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *const c_void;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> c_int;
}

/// Does nothing when the manifest already sets it, as Windows then rejects these calls.
pub fn match_javaw(jre: &Path) {
    if is_java8(jre) || !set_per_monitor() {
        unsafe { SetProcessDPIAware() };
    }
}

fn is_java8(jre: &Path) -> bool {
    jre.join("lib/rt.jar").exists() || jre.join("jre/lib/rt.jar").exists()
}

/// False before Windows 10 1607.
fn set_per_monitor() -> bool {
    const NAME: &CStr = c"SetProcessDpiAwarenessContext";
    unsafe {
        let address = GetProcAddress(GetModuleHandleA(c"user32.dll".as_ptr()), NAME.as_ptr());
        if address.is_null() {
            return false;
        }
        let set: unsafe extern "system" fn(isize) -> c_int = std::mem::transmute(address);
        set(PER_MONITOR_AWARE_V2) != 0 || set(PER_MONITOR_AWARE) != 0
    }
}
