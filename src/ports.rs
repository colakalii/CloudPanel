// Windows PnP enumeration. Store the physical port only after a healthy install.
pub const SAVED: &str = r"C:\Program Files\CloudIII-Guard\port.txt";
#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_Device_ID_List_SizeW(n: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, buf: *mut u16, n: u32, flags: u32) -> u32;
    fn CM_Get_Device_IDW(d: u32, buf: *mut u16, n: u32, flags: u32) -> u32;
}
fn nodes() -> Vec<String> {
    let usb = [85u16, 83, 66, 0];
    let flags = 0x101;
    let mut len = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut len, usb.as_ptr(), flags) != 0 || len > 1_000_000 {
            return vec![];
        }
        let mut b = vec![0; len as usize];
        if CM_Get_Device_ID_ListW(usb.as_ptr(), b.as_mut_ptr(), len, flags) != 0 {
            return vec![];
        }
        b.split(|v| *v == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf16_lossy(a).to_ascii_uppercase())
            .collect()
    }
}
#[derive(PartialEq, Debug)]
struct Port {
    hub: String,
    port: u32,
}
impl Port {
    fn from_node(d: u32) -> Option<Self> {
        let mut p = 0;
        let mut b = [0u16; 256];
        unsafe {
            if CM_Get_Parent(&mut p, d, 0) != 0 || CM_Get_Device_IDW(p, b.as_mut_ptr(), 256, 0) != 0
            {
                return None;
            }
        }
        let hub = String::from_utf16_lossy(&b)
            .trim_end_matches('\0')
            .to_ascii_uppercase();
        let a = property(d, 0x1d)?;
        let port = u32::from(a[0]) + (u32::from(a[1]) << 16);
        Some(Self { hub, port })
    }
    fn saved() -> Option<Self> {
        let data = std::fs::read_to_string(SAVED).ok()?;
        let (h, p) = data.split_once('\n')?;
        let port = p.trim().parse().ok()?;
        if !h.starts_with(r"USB\")
            || !h
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"\\&_-".contains(&c))
            || !(1..=255).contains(&port)
        {
            return None;
        }
        Some(Self {
            hub: h.into(),
            port,
        })
    }
    fn path(&self) -> String {
        format!(
            r"\\?\{}#{{f18a0e88-c30c-11d0-8815-00a0c906bed8}}",
            self.hub.replace('\\', "#")
        )
    }
}
fn headset(ids: &[String]) -> Option<u32> {
    let mut candidates = ids
        .iter()
        .filter(|v| v.starts_with(r"USB\VID_03F0&PID_089D\"))
        .filter_map(|s| locate(s));
    let d = candidates.next()?;
    if candidates.next().is_some() {
        return None;
    }
    Some(d)
}
#[cfg(not(standalone))]
pub fn save_port() -> io::Result<()> {
    let p = headset(&nodes())
        .and_then(Port::from_node)
        .filter(|p| p.hub.starts_with(r"USB\") && (1..=255).contains(&p.port))
        .ok_or_else(|| io::Error::other("Connect one wired Cloud III"))?;
    std::fs::write(SAVED, format!("{}\n{}", p.hub, p.port))
}
fn failure() -> Option<(Port, String)> {
    let target = Port::saved()?;
    for id in nodes()
        .into_iter()
        .filter(|s| s.starts_with(r"USB\VID_0000&PID_0002\"))
    {
        if let Some(d) = locate(&id) {
            if Port::from_node(d).as_ref() == Some(&target)
                && status(d).is_some_and(|(_, p)| p == 43)
                && property(d, 2).is_some_and(|b| {
                    String::from_utf16_lossy(b.split(|v| *v == 0).next().unwrap())
                        .eq_ignore_ascii_case(r"USB\DEVICE_DESCRIPTOR_FAILURE")
                })
            {
                return Some((target, id));
            }
        }
    }
    None
}
pub fn check() -> State {
    let ids = nodes();
    if let Some(d) = headset(&ids) {
        if let Some(expected) = Port::saved() {
            if Port::from_node(d) != Some(expected) {
                return State::OtherPort;
            }
        }
        let ok = ids
            .iter()
            .filter(|id| id.starts_with(r"USB\VID_03F0&PID_089D&MI_00\"))
            .filter_map(|id| locate(id))
            .any(|a| {
                let mut p = 0;
                (unsafe { CM_Get_Parent(&mut p, a, 0) } == 0)
                    && p == d
                    && status(a).is_some_and(|(s, c)| c == 0 && s & 8 != 0)
            });
        return if ok { State::Ready } else { State::Partial };
    }
    if failure().is_some() {
        State::Failed
    } else {
        State::Absent
    }
}
#[test]
#[ignore = "requires a wired Cloud III"]
fn connected() {
    assert_eq!(check(), State::Ready);
    let p = Port::from_node(headset(&nodes()).unwrap()).unwrap();
    assert!(p.port > 0);
    assert!(p.path().starts_with(r"\\?\USB#"));
}
