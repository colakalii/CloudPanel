use crate::{
    bridge,
    sound::{self, Mix, ROOT},
};
use std::{fs, io, os::windows::process::CommandExt, path::Path, process::Command};
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
fn startup(enable: bool) -> io::Result<()> {
    let mut reg = Command::new(r"C:\Windows\System32\reg.exe");
    reg.creation_flags(0x08000000);
    let path = std::env::current_exe()?;
    if enable {
        reg.args([
            "add",
            RUN,
            "/v",
            "CloudIII7",
            "/t",
            "REG_SZ",
            "/d",
            &format!("\"{}\" --bridge", path.display()),
            "/f",
        ]);
    } else {
        reg.args(["delete", RUN, "/v", "CloudIII7", "/f"]);
    }
    let result = reg.output()?;
    if !result.status.success() && enable {
        return Err(io::Error::other("Otomatik başlatma kaydedilemedi"));
    }
    Ok(())
}
pub fn profile(m: &Mix, active: bool) -> String {
    if m.fx.on(64) {
        return "# CloudIII bypass".into();
    }
    let mut fx = m.clone();
    if active {
        fx.surround = false;
        fx.space = 0;
        fx.pre = false;
        fx.swap = false;
    }
    fx.config()
}
pub fn switch(dir: &Path, on: bool) -> io::Result<()> {
    if on
        && (crate::devices::Port::Headphones.id().is_empty()
            || crate::devices::Port::Spatial.id().is_empty())
    {
        return Err(io::Error::other(
            "Cloud III ve HyperX 7.1 aygıtlarının bağlı olduğunu doğrula.",
        ));
    }
    let flag = dir.join("enabled");
    let m = Mix::load(&dir.join("mix.txt")).unwrap_or_default();
    let config = Path::new(ROOT).join("CloudIII-Panel.txt");
    let backup = dir.join("previous-apo.txt");
    if on {
        if !flag.exists() {
            if config.exists() {
                let prev = fs::read_to_string(&config)?;
                fs::write(&backup, &prev)?;
                if prev.contains("Copy: FLX=") || prev.contains("Copy: XL=") {
                    sound::apply(Path::new(ROOT), &profile(&m, true))?;
                }
            }
            fs::write(&flag, "7.1")?;
        }
        if let Err(e) = startup(true).and_then(|_| {
            if !bridge::running() {
                Command::new(std::env::current_exe()?)
                    .arg("--bridge")
                    .creation_flags(0x08000000)
                    .spawn()?;
            }
            Ok(())
        }) {
            let _ = fs::remove_file(flag);
            let _ = startup(false);
            if let Ok(prev) = fs::read_to_string(backup) {
                let _ = sound::apply(Path::new(ROOT), &prev);
            }
            return Err(e);
        }
    } else {
        if flag.exists() {
            fs::remove_file(flag)?;
        }
        startup(false)?;
        if let Ok(current) = fs::read_to_string(config) {
            if current == profile(&m, true) {
                sound::apply(Path::new(ROOT), &m.config())?
            }
        }
    }
    Ok(())
}

pub fn panel_enabled() -> bool {
    use windows_sys::{core::w, Win32::System::Registry::*};
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            w!("CloudPanel"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        ) == 0
    }
}
pub fn panel_start(on: bool) -> io::Result<()> {
    let mut cmd = Command::new(r"C:\Windows\System32\reg.exe");
    cmd.creation_flags(0x08000000);
    if on {
        cmd.args([
            "add",
            RUN,
            "/v",
            "CloudPanel",
            "/t",
            "REG_SZ",
            "/d",
            &format!("\"{}\" --tray", std::env::current_exe()?.display()),
            "/f",
        ]);
    } else {
        cmd.args(["delete", RUN, "/v", "CloudPanel", "/f"]);
    }
    if cmd.output()?.status.success() && panel_enabled() == on {
        Ok(())
    } else {
        Err(io::Error::other("Otomatik başlatma değiştirilemedi"))
    }
}
