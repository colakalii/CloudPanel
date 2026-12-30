use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::io::AsRawHandle,
    os::windows::process::CommandExt,
    process::Command,
    thread::sleep,
    time::Duration,
};
include!("ports.rs");
#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Locate_DevNodeW(d: *mut u32, id: *const u16, f: u32) -> u32;
    fn CM_Get_DevNode_Status(s: *mut u32, p: *mut u32, d: u32, f: u32) -> u32;
    fn CM_Get_Parent(p: *mut u32, d: u32, f: u32) -> u32;
    fn CM_Get_DevNode_Registry_PropertyW(
        d: u32,
        k: u32,
        t: *mut u32,
        b: *mut u8,
        len: *mut u32,
        f: u32,
    ) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn DeviceIoControl(
        h: *mut std::ffi::c_void,
        c: u32,
        b: *mut u32,
        n: u32,
        o: *mut u32,
        m: u32,
        r: *mut u32,
        a: *mut u8,
    ) -> i32;
}
pub fn locate(id: &str) -> Option<u32> {
    let mut d = 0;
    let w: Vec<_> = id.encode_utf16().chain([0]).collect();
    (unsafe { CM_Locate_DevNodeW(&mut d, w.as_ptr(), 0) } == 0).then_some(d)
}
fn status(d: u32) -> Option<(u32, u32)> {
    let (mut s, mut p) = (0, 0);
    (unsafe { CM_Get_DevNode_Status(&mut s, &mut p, d, 0) } == 0).then_some((s, p))
}
fn property(d: u32, k: u32) -> Option<[u16; 256]> {
    let mut b = [0u16; 256];
    let mut len = 512;
    (unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            d,
            k,
            std::ptr::null_mut(),
            b.as_mut_ptr().cast(),
            &mut len,
            0,
        )
    } == 0)
        .then_some(b)
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum State {
    Ready,
    OtherPort,
    Partial,
    Failed,
    Absent,
}
fn cycle(h: &File, port: &Port) -> io::Result<()> {
    if failure().as_ref().map(|v| &v.0) != Some(port) || check() != State::Failed {
        return Err(io::Error::other("port changed"));
    }
    let mut b = [port.port, 0];
    let mut n = 0;
    let p = b.as_mut_ptr();
    // Windows SDK usbioctl.h: FILE_DEVICE_USB, function 273, METHOD_BUFFERED.
    if unsafe {
        DeviceIoControl(
            h.as_raw_handle(),
            0x220444,
            p,
            8,
            p,
            8,
            &mut n,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub fn recover() -> String {
    let mut log = String::new();
    for i in 0..5 {
        let s = check();
        log += &format!("{s:?} ");
        match s {
            State::Ready | State::OtherPort => return log,
            State::Failed => {
                sleep(Duration::from_secs(2));
                if check() != State::Failed {
                    continue;
                }
                let Some((port, error_id)) = failure() else {
                    continue;
                };
                let result = OpenOptions::new()
                    .write(true)
                    .open(port.path())
                    .and_then(|h| cycle(&h, &port));
                log += &format!("cycle={result:?} ");
                sleep(Duration::from_secs(7));
                if check() == State::Failed {
                    let r = Command::new(r"C:\Windows\System32\pnputil.exe")
                        .args(["/restart-device", &error_id])
                        .creation_flags(0x08000000)
                        .status();
                    log += &format!("restart={r:?} ");
                    sleep(Duration::from_secs(6));
                }
                return log + &format!("final={:?}", check());
            }
            _ => {
                if i < 4 {
                    sleep(Duration::from_secs(5))
                }
            }
        }
    }
    log
}
