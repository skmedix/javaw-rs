//! Replaces one function a loaded DLL imports, for that DLL only.

use std::ffi::{c_int, c_void, CStr};

const PE_OFFSET: usize = 0x3c;
/// From the PE signature: the 24-byte headers, then the import entry of a 64-bit optional header.
const IMPORT_DIRECTORY: usize = 24 + 120;
const DESCRIPTOR_SIZE: usize = 20;
const DESCRIPTOR_FIRST_THUNK: usize = 16;
const IMPORT_BY_ORDINAL: u64 = 1 << 63;
const PAGE_READWRITE: u32 = 0x04;

#[link(name = "kernel32")]
extern "system" {
    fn VirtualProtect(address: *mut c_void, size: usize, protect: u32, old: *mut u32) -> c_int;
}

unsafe fn read_u32(base: *const u8, offset: usize) -> usize {
    base.add(offset).cast::<u32>().read_unaligned() as usize
}

/// Points `module`'s import of `name` at `replacement`. False when it does not import it.
///
/// # Safety
/// `module` must be a loaded 64-bit module, and `replacement` must match the import's signature.
pub unsafe fn replace_import(module: *mut c_void, name: &CStr, replacement: *const c_void) -> bool {
    let base = module as *mut u8;
    let pe = read_u32(base, PE_OFFSET);
    let imports = read_u32(base, pe + IMPORT_DIRECTORY);
    if imports == 0 {
        return false;
    }

    let mut descriptor = imports;
    loop {
        let names = read_u32(base, descriptor);
        let addresses = read_u32(base, descriptor + DESCRIPTOR_FIRST_THUNK);
        if names == 0 || addresses == 0 {
            return false;
        }
        for index in 0.. {
            let entry = base.add(names).cast::<u64>().add(index).read();
            if entry == 0 {
                break;
            }
            // The name follows a two-byte hint.
            if entry & IMPORT_BY_ORDINAL != 0
                || CStr::from_ptr(base.add(entry as usize + 2).cast()) != name
            {
                continue;
            }
            let slot = base.add(addresses).cast::<*const c_void>().add(index);
            let size = std::mem::size_of::<*const c_void>();
            let mut old = 0;
            if VirtualProtect(slot.cast(), size, PAGE_READWRITE, &mut old) == 0 {
                return false;
            }
            slot.write(replacement);
            VirtualProtect(slot.cast(), size, old, &mut old);
            return true;
        }
        descriptor += DESCRIPTOR_SIZE;
    }
}
