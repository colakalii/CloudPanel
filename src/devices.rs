//! Resolve only active, unambiguous Windows audio endpoints on this machine.
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows_sys::Win32::System::Registry::*;
#[derive(Copy, Clone)]
pub enum Port {
    Headphones,
    Microphone,
    Spatial,
    Mix,
    VirtualMic,
}
use Port::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
fn read(path: &str, name: &str, kind: u32) -> Option<Vec<u16>> {
    let mut buf = vec![0u16; 512];
    let mut size = 1024;
    if unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(path).as_ptr(),
            wide(name).as_ptr(),
            kind,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    } != 0
    {
        return None;
    }
    buf.truncate(size as usize / 2);
    Some(buf)
}
fn prop(path: &str, k: &str) -> Option<String> {
    let s = read(path, k, RRF_RT_REG_SZ)?;
    Some(
        String::from_utf16_lossy(&s)
            .trim_end_matches('\0')
            .to_owned(),
    )
}
fn find(port: Port) -> Option<String> {
    let capture = matches!(port, Microphone | VirtualMic);
    let path = format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\{}",
        if capture { "Capture" } else { "Render" }
    );
    let mut h = std::ptr::null_mut();
    if unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            wide(&path).as_ptr(),
            0,
            KEY_READ,
            &mut h,
        )
    } != 0
    {
        return None;
    }
    let key = Key(h);
    let mut matched = None;
    for i in 0..1024 {
        let mut id = [0u16; 128];
        let mut n = id.len() as u32;
        if unsafe {
            RegEnumKeyExW(
                key.0,
                i,
                id.as_mut_ptr(),
                &mut n,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0
        {
            break;
        }
        let guid = String::from_utf16_lossy(&id[..n as usize]).to_ascii_lowercase();
        if !valid(&guid) {
            continue;
        }
        let node = format!(r"{path}\{guid}");
        if read(&node, "DeviceState", RRF_RT_REG_DWORD).as_deref() != Some(&[1, 0]) {
            continue;
        }
        let props = format!(r"{node}\Properties");
        let hw = prop(&props, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6").unwrap_or_default();
        let name = prop(&props, "{a45c254e-df1c-4efd-8020-67d146a850e0},2").unwrap_or_default();
        let yes = match port {
            Headphones | Microphone => hw.eq_ignore_ascii_case("HyperX Cloud III"),
            _ => {
                hw.eq_ignore_ascii_case("HyperX Virtual Audio Device")
                    && name.eq_ignore_ascii_case(match port {
                        Spatial => "NGENUITY - 8 Channel Spatial",
                        Mix => "NGENUITY - Microphone Mix",
                        _ => "NGENUITY - Microphone",
                    })
            }
        };
        if yes {
            if matched.is_some() {
                return None;
            }
            matched = Some(format!("{{0.0.{}.00000000}}.{guid}", capture as u8));
        }
    }
    matched
}
fn valid(g: &str) -> bool {
    g.len() == 38
        && g.bytes().enumerate().all(|(i, b)| match i {
            0 => b == b'{',
            37 => b == b'}',
            9 | 14 | 19 | 24 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}
static CACHE: [OnceLock<(String, Vec<u16>)>; 5] = [const { OnceLock::new() }; 5];
impl Port {
    fn get(self) -> Option<&'static (String, Vec<u16>)> {
        let cell = &CACHE[self as usize];
        if cell.get().is_none() {
            let id = find(self)?;
            let _ = cell.set((id.clone(), wide(&id)));
        }
        cell.get()
    }
    pub fn id(self) -> &'static str {
        self.get().map_or("", |v| &v.0)
    }
    pub fn ptr(self) -> PCWSTR {
        self.get()
            .map_or(windows::core::w!(""), |v| PCWSTR(v.1.as_ptr()))
    }
    pub fn guid(self) -> &'static str {
        self.id()
            .rsplit_once(".{")
            .map_or("{00000000-0000-0000-0000-000000000000}", |_| {
                &self.id()[self.id().len() - 38..]
            })
    }
}
#[test]
fn validate() {
    assert!(valid("{00000000-0000-0000-0000-000000000000}"));
    assert!(!valid("all\nDevice: all"));
}
#[test]
#[ignore]
fn discover() {
    for port in [Headphones, Microphone, Spatial, Mix, VirtualMic] {
        assert!(!port.id().is_empty());
        assert!(valid(port.guid()));
    }
    assert!(crate::voice::clean_enabled().is_some())
}
