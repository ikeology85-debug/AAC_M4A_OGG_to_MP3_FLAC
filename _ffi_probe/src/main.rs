// Minimal pure-Win32-FFI probe: no `windows` crate, only #[link] imports.
// Goal: verify the gnu toolchain can build & run raw Win32 FFI calls.

#[link(name = "kernel32")]
extern "system" {
    fn GetTickCount64() -> u64;
    fn GetComputerNameW(lpBuffer: *mut u16, nSize: *mut u32) -> i32;
    fn Beep(dwFreq: u32, dwDuration: u32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(hWnd: *mut core::ffi::c_void, lpText: *const u16, lpCaption: *const u16, uType: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn main() {
    unsafe {
        let tick = GetTickCount64();
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        let ok = GetComputerNameW(buf.as_mut_ptr(), &mut len);
        let name = String::from_utf16_lossy(&buf[..len as usize]);
        println!("GetTickCount64 = {tick}");
        println!("GetComputerNameW ok={ok} name={name}");
        let beep_ok = Beep(440, 120);
        println!("Beep(440,120) ok={}", beep_ok != 0);
        // user32 import stays linked but is not invoked (MessageBoxW would block).
        let _ = MessageBoxW as *const ();
        let _ = wide("keep helper referenced");
        println!("PROBE_OK");
    }
}