#![cfg_attr(standalone, windows_subsystem = "windows")]
#[cfg(standalone)]
mod usb;
#[cfg(not(standalone))]
use crate::usb;
use std::{
    fs,
    io::{self, Write},
    os::windows::process::CommandExt,
    process::Command,
};
const DIR: &str = r"C:\Program Files\CloudIII-Guard";
const TASK: &str = "CloudIII-USB-Guard";
fn task(args: &[&str]) -> io::Result<()> {
    let r = Command::new(r"C:\Windows\System32\schtasks.exe")
        .creation_flags(0x08000000)
        .args(args)
        .status()?;
    if r.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("schtasks {r}")))
    }
}
pub fn run() -> io::Result<()> {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let exe = format!(r"{DIR}\Guard.exe");
    let log = format!(r"{DIR}\usb.log");
    match arg.as_str() {
        #[cfg(not(standalone))]
        "--install" => {
            if usb::check() != usb::State::Ready {
                return Err(io::Error::other("wrong port"));
            }
            fs::create_dir(DIR)?;
            let result = (|| -> io::Result<()> {
                #[cfg(not(standalone))]
                usb::save_port()?;
                fs::write(&exe, include_bytes!(concat!(env!("OUT_DIR"), "/Guard.exe")))?;
                task(&[
                    "/Create",
                    "/TN",
                    TASK,
                    "/SC",
                    "ONSTART",
                    "/DELAY",
                    "0000:35",
                    "/RU",
                    "SYSTEM",
                    "/TR",
                    &format!("\"{exe}\" --boot"),
                ])?;
                Ok(())
            })();
            if result.is_err() {
                let _ = fs::remove_file(&exe);
                let _ = fs::remove_file(usb::SAVED);
                let _ = fs::remove_dir(DIR);
            }
            result
        }
        "--remove" => {
            task(&["/Delete", "/TN", TASK, "/F"])?;
            fs::remove_file(exe)?;
            let _ = fs::remove_file(log);
            let _ = fs::remove_file(usb::SAVED);
            let _ = fs::remove_dir(DIR);
            Ok(())
        }
        "--boot" | "--repair" => {
            let result = usb::recover();
            if std::path::Path::new(DIR).is_dir() {
                let mut file = fs::OpenOptions::new().create(true).append(true).open(log)?;
                writeln!(
                    file,
                    "{:?} {} {}",
                    std::time::SystemTime::now(),
                    arg,
                    result
                )?;
            }
            if usb::check() == usb::State::Ready {
                Ok(())
            } else {
                Err(io::Error::other(result))
            }
        }
        "--check" => {
            if usb::check() == usb::State::Ready {
                Ok(())
            } else {
                Err(io::Error::other("not ready"))
            }
        }
        _ => Err(io::Error::other("invalid command")),
    }
}
#[cfg(standalone)]
fn main() {
    if run().is_err() {
        std::process::exit(1)
    }
}
