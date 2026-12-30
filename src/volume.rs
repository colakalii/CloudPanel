use windows::{
    core::{Interface, Result},
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator},
        System::Com::*,
    },
};
pub fn level(set: Option<i32>) -> Result<(i32, bool)> {
    endpoint(crate::devices::Port::Headphones.ptr(), set, None)
}
pub fn mic(set: Option<i32>, mute: Option<bool>) -> Result<(i32, bool)> {
    endpoint(crate::devices::Port::Microphone.ptr(), set, mute)
}
pub(crate) fn endpoint(
    id: windows::core::PCWSTR,
    set: Option<i32>,
    mute: Option<bool>,
) -> Result<(i32, bool)> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let dev: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let headphones = dev.GetDevice(id)?;
            let vol: IAudioEndpointVolume = headphones.Activate(CLSCTX_ALL, None)?;
            if let Some(m) = mute {
                vol.SetMute(m, std::ptr::null())?;
            }
            if let Some(v) = set {
                vol.SetMasterVolumeLevelScalar(v.clamp(0, 100) as f32 / 100., std::ptr::null())?;
            }
            Ok((
                (vol.GetMasterVolumeLevelScalar()? * 100.).round() as i32,
                vol.GetMute()?.as_bool(),
            ))
        })();
        if init.is_ok() {
            CoUninitialize()
        }
        result
    }
}
#[test]
#[ignore = "requires local headphones"]
fn physical() {
    println!("Cloud III {:?}", level(None).unwrap())
}

pub fn sessions(chat: bool, v: i32) -> Result<usize> {
    use windows::Win32::Media::Audio::*;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            return Err(windows::core::Error::from_win32());
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of_val(&e) as _;
        let mut ids = vec![];
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let name = String::from_utf16_lossy(&e.szExeFile);
            let name = name.trim_end_matches(char::from(0));
            if if chat {
                name.eq_ignore_ascii_case("Discord.exe")
            } else {
                crate::profiles::game(name).is_some()
            } {
                ids.push(e.th32ProcessID)
            }
            ok = Process32NextW(snap, &mut e);
        }
        windows_sys::Win32::Foundation::CloseHandle(snap);
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| {
            let d: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let mut count = 0;
            for id in [
                crate::devices::Port::Headphones.ptr(),
                crate::devices::Port::Spatial.ptr(),
            ] {
                let Ok(device) = d.GetDevice(id) else {
                    continue;
                };
                let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
                let list = manager.GetSessionEnumerator()?;
                for i in 0..list.GetCount()? {
                    let session = list.GetSession(i)?;
                    let ctrl: IAudioSessionControl2 = session.cast()?;
                    if ids.contains(&ctrl.GetProcessId()?) {
                        let vol: ISimpleAudioVolume = session.cast()?;
                        if v >= 0 {
                            vol.SetMasterVolume(v.min(100) as f32 / 100., std::ptr::null())?;
                        }
                        count += 1;
                    }
                }
            }
            Ok(count)
        })();
        if init.is_ok() {
            CoUninitialize()
        }
        r
    }
}
#[test]
#[ignore]
fn devices() {
    println!(
        "mic {:?} games {} chat {}",
        mic(None, None).unwrap(),
        sessions(false, -1).unwrap(),
        sessions(true, -1).unwrap()
    );
}
