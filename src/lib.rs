#![cfg(windows)]

use std::ffi::{c_char, c_int, c_void, CStr, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

mod dpi;
mod iat;

type Module = *mut c_void;

// The NVIDIA and AMD drivers look for these exports.
#[no_mangle]
#[used]
#[allow(non_upper_case_globals)]
pub static NvOptimusEnablement: u32 = 1;

#[no_mangle]
#[used]
#[allow(non_upper_case_globals)]
pub static AmdPowerXpressRequestHighPerformance: u32 = 1;

/// Distinct from the JVM's own exit codes.
const EXIT_NOT_STARTED: i32 = 86;

const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x8;
const CP_ACP: u32 = 0;
const CP_UTF8: u32 = 65001;
const WC_NO_BEST_FIT_CHARS: u32 = 0x400;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

#[link(name = "kernel32")]
extern "system" {
    fn GetACP() -> u32;
    fn GetCommandLineA() -> *const c_char;
    fn GetModuleFileNameA(module: Module, buffer: *mut c_char, size: u32) -> u32;
    fn GetProcAddress(module: Module, name: *const c_char) -> *const c_void;
    fn LoadLibraryExW(path: *const u16, file: *mut c_void, flags: u32) -> Module;
    fn SetDllDirectoryW(path: *const u16) -> c_int;
    fn SetLastError(code: u32);
    fn WideCharToMultiByte(
        code_page: u32,
        flags: u32,
        wide: *const u16,
        wide_len: c_int,
        out: *mut c_char,
        out_len: c_int,
        default_char: *const c_char,
        used_default: *mut c_int,
    ) -> c_int;
}

/// `StdArg` in the JDK's java.h.
#[repr(C)]
struct StdArg {
    arg: *mut c_char,
    has_wildcard: u8,
}

type CmdToArgs = unsafe extern "C" fn(*const c_char);
type GetStdArgc = unsafe extern "C" fn() -> c_int;
type GetStdArgs = unsafe extern "C" fn() -> *const StdArg;
type Launch = unsafe extern "C" fn(
    argc: c_int,
    argv: *mut *mut c_char,
    jargc: c_int,
    jargv: *const *const c_char,
    appclassc: c_int,
    appclassv: *const *const c_char,
    fullversion: *const c_char,
    dotversion: *const c_char,
    pname: *const c_char,
    lname: *const c_char,
    javaargs: u8,
    cpwildcard: u8,
    javaw: u8,
    ergo: c_int,
) -> c_int;

/// The C entry point. Rust's own `main` would first install a stack overflow handler, which then
/// fires for every StackOverflowError Java throws and catches.
#[macro_export]
macro_rules! entry_point {
    () => {
        #[no_mangle]
        extern "C" fn main() -> std::ffi::c_int {
            $crate::run()
        }
    };
}

pub fn run() -> ! {
    let code = match launch() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("javaw-rs could not start Java: {message}");
            EXIT_NOT_STARTED
        }
    };
    std::process::exit(code)
}

fn launch() -> Result<c_int, String> {
    let jre = std::env::var_os("MINECRAFT_JRE_LOCATION")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or("MINECRAFT_JRE_LOCATION is not set")?;
    let bin = jre.join("bin");
    dpi::match_javaw(&jre);

    // Java's DLLs find each other in the exe's folder, which this exe does not share.
    if unsafe { SetDllDirectoryW(wide(bin.as_os_str()).as_ptr()) } == 0 {
        return Err(last_error("could not set the DLL folder", &bin));
    }

    let jli_path = bin.join("jli.dll");
    let jli = unsafe {
        LoadLibraryExW(
            wide(jli_path.as_os_str()).as_ptr(),
            null_mut(),
            LOAD_WITH_ALTERED_SEARCH_PATH,
        )
    };
    if jli.is_null() {
        return Err(last_error("could not load", &jli_path));
    }

    pretend_to_be_in(jli, &bin)?;

    unsafe {
        let cmd_to_args: CmdToArgs = std::mem::transmute(symbol(jli, c"JLI_CmdToArgs")?);
        let get_argc: GetStdArgc = std::mem::transmute(symbol(jli, c"JLI_GetStdArgc")?);
        let get_args: GetStdArgs = std::mem::transmute(symbol(jli, c"JLI_GetStdArgs")?);
        let launch: Launch = std::mem::transmute(symbol(jli, c"JLI_Launch")?);

        // The JDK's own parser, so quoting and wildcards behave exactly like javaw.exe.
        cmd_to_args(GetCommandLineA());
        let argc = get_argc();
        let args = std::slice::from_raw_parts(get_args(), argc as usize);
        let mut argv: Vec<*mut c_char> = args.iter().map(|arg| arg.arg).collect();
        argv.push(null_mut());

        Ok(launch(
            argc,
            argv.as_mut_ptr(),
            0,
            null(),
            0,
            null(),
            c"1.8".as_ptr(),
            c"1.8".as_ptr(),
            c"java".as_ptr(),
            c"java".as_ptr(),
            0,
            1,
            // Not javaw: that is what makes Java report errors in a dialog.
            0,
            0,
        ))
    }
}

/// `<jre>\bin\javaw.exe`, in the code page jli reads paths in.
static JAVAW_PATH: OnceLock<Vec<u8>> = OnceLock::new();

/// Java looks for its files next to the running exe, so its launcher is told that is javaw.exe.
fn pretend_to_be_in(jli: Module, bin: &Path) -> Result<(), String> {
    let javaw = to_ansi(&bin.join("javaw.exe"))
        .ok_or_else(|| format!("the system code page cannot represent {}", bin.display()))?;
    JAVAW_PATH.get_or_init(|| javaw);
    let hook = module_file_name as *const c_void;
    if unsafe { iat::replace_import(jli, c"GetModuleFileNameA", hook) } {
        Ok(())
    } else {
        Err("jli.dll does not look like a supported Java launcher".into())
    }
}

unsafe extern "system" fn module_file_name(module: Module, buffer: *mut c_char, size: u32) -> u32 {
    let path = match JAVAW_PATH.get() {
        Some(path) if module.is_null() && size > 0 => path,
        _ => return GetModuleFileNameA(module, buffer, size),
    };
    // Same contract as the real one: truncate, terminate and flag a buffer that is too small.
    let copied = path.len().min(size as usize - 1);
    std::ptr::copy_nonoverlapping(path.as_ptr().cast(), buffer, copied);
    *buffer.add(copied) = 0;
    if copied < path.len() {
        SetLastError(ERROR_INSUFFICIENT_BUFFER);
        return size;
    }
    copied as u32
}

/// The path in the process code page, or `None` when a character would be lost.
fn to_ansi(path: &Path) -> Option<Vec<u8>> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    // Windows rejects both the flag and the report for UTF-8, which loses nothing anyway.
    let utf8 = unsafe { GetACP() } == CP_UTF8;
    let flags = if utf8 { 0 } else { WC_NO_BEST_FIT_CHARS };
    let mut lossy: c_int = 0;
    let lossy_ptr: *mut c_int = if utf8 { null_mut() } else { &mut lossy };
    let mut out = vec![0u8; wide.len() * 4];
    let length = unsafe {
        WideCharToMultiByte(
            CP_ACP,
            flags,
            wide.as_ptr(),
            wide.len() as c_int,
            out.as_mut_ptr().cast(),
            out.len() as c_int,
            null(),
            lossy_ptr,
        )
    };
    if length <= 0 || lossy != 0 {
        return None;
    }
    out.truncate(length as usize);
    Some(out)
}

unsafe fn symbol(module: Module, name: &CStr) -> Result<*const c_void, String> {
    let address = GetProcAddress(module, name.as_ptr());
    if address.is_null() {
        return Err(format!("jli.dll has no {}", name.to_string_lossy()));
    }
    Ok(address)
}

fn last_error(what: &str, path: &Path) -> String {
    let error = std::io::Error::last_os_error();
    format!("{what} {}: {error}", path.display())
}

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(Some(0)).collect()
}
