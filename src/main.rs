#![windows_subsystem = "windows"]
mod bridge;
mod design;
mod devices;
mod effects;
mod guard;
mod lang;
mod meters;
mod profiles;
mod routing;
mod sound;
mod studio;
mod tray;
mod usb;
mod voice;
mod volume;
use eframe::egui::{self, Color32 as C};
use sound::*;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    time::Duration,
};

const GUARD: &str = r"C:\Program Files\CloudIII-Guard\Guard.exe";
const LOG: &str = r"C:\Program Files\CloudIII-Guard\usb.log";
fn admin(arg: &str) -> io::Result<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*, UI::Shell::*};
    let exe: Vec<_> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let param: Vec<_> = arg.encode_utf16().chain([0]).collect();
    unsafe {
        let mut s: SHELLEXECUTEINFOW = std::mem::zeroed();
        s.cbSize = std::mem::size_of_val(&s) as _;
        s.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        s.lpVerb = windows_sys::core::w!("runas");
        s.lpFile = exe.as_ptr();
        s.lpParameters = param.as_ptr();
        if ShellExecuteExW(&mut s) == 0 {
            return Err(io::Error::last_os_error());
        }
        WaitForSingleObject(s.hProcess, 90000);
        let mut code = 1;
        GetExitCodeProcess(s.hProcess, &mut code);
        CloseHandle(s.hProcess);
        Ok(code == 0)
    }
}
mod diagnostics;
use diagnostics::{playback, route, Route};
struct Panel {
    studio: studio::Studio,
    volume: Option<(i32, bool)>,
    prefs: bool,
    tray_ok: bool,
    mix: Mix,
    dir: PathBuf,
    msg: String,
    rx: Option<mpsc::Receiver<String>>,
    state: usb::State,
    route: Route,
    result: &'static str,
    last: std::time::Instant,
}
impl Panel {
    fn action(&mut self, arg: &'static str, ok: &'static str) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.msg = "Windows yönetici onayı bekleniyor…".into();
        std::thread::spawn(move || {
            let _ = tx.send(match admin(arg) {
                Ok(true) => ok.into(),
                Ok(false) => {
                    "İşlem tamamlanamadı. USB durumunu ve görev kaydını kontrol edin.".into()
                }
                Err(e) => e.to_string(),
            });
        });
    }
    fn apply(&mut self, off: bool) {
        if !off {
            self.mix.fx.flags &= !64;
        }
        let s = if off {
            "# CloudIII bypass\n".to_string()
        } else {
            routing::profile(&self.mix, self.dir.join("enabled").exists())
        };
        let applied = apply(Path::new(ROOT), &s);
        if applied.is_ok() {
            profiles::override_game();
        }
        self.msg = match applied {
            Ok(()) => {
                if off {
                    self.mix.fx.flags |= 64;
                    let _ = self.mix.save(&self.dir.join("mix.txt"));
                    "Efektler kapalı. Aktarım sürüyor.".into()
                } else {
                    match self.mix.save(&self.dir.join("mix.txt")) {
                        Ok(()) => "Profil yazıldı ve ayarlar kaydedildi.".into(),
                        Err(e) => format!("Profil yazıldı, ayarlar kaydedilemedi. {e}"),
                    }
                }
            }
            Err(e) => format!("APO dosyası yazılamadı • {e}"),
        };
    }
    fn save(&mut self, export: bool) {
        let p = self
            .dir
            .join(if export { "CloudIII.txt" } else { "mix.txt" });
        let r = if export {
            fs::write(&p, self.mix.config())
        } else {
            self.mix.save(&p)
        };
        self.msg = match r {
            Ok(()) => format!("Kaydedildi • {}", p.display()),
            Err(e) => e.to_string(),
        };
    }
}
impl eframe::App for Panel {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !tray::visible() {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        if let Some((eq, msg)) = profiles::pending() {
            self.mix = eq;
            self.msg = msg;
        }
        if let Some(m) = profiles::msg() {
            self.msg = m;
        }
        if let Some(Ok(s)) = self.rx.as_ref().map(|r| r.try_recv()) {
            self.msg = s;
            self.rx = None
        }
        if self.last.elapsed().as_secs() >= 2 {
            self.route = route();
            self.volume = volume::level(None).ok();
            self.studio.mic = volume::mic(None, None).ok();
            self.result = diagnostics::last_run();
            self.state = usb::check();
            self.last = std::time::Instant::now()
        }
        studio::render(self, ctx);
    }
}
fn main() -> eframe::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--route") => std::process::exit(match route() {
            Route::Headset => 0,
            Route::Remote => 3,
            Route::Missing => 2,
        }),
        Some("--check-output") => std::process::exit(if playback() { 0 } else { 2 }),
        Some("--check") => std::process::exit(if usb::check() == usb::State::Ready {
            0
        } else {
            1
        }),
        Some("--install" | "--remove" | "--repair") => {
            std::process::exit(if guard::run().is_ok() { 0 } else { 1 })
        }
        _ => (),
    }
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("CloudIII-Panel");
    let _ = fs::create_dir_all(&dir);
    lang::init(&dir);
    if let Some(a @ ("--enable7" | "--disable7")) = std::env::args().nth(1).as_deref() {
        std::process::exit(if routing::switch(&dir, a == "--enable7").is_ok() {
            0
        } else {
            1
        })
    }
    if let Some(a @ ("--bridge" | "--probe7")) = std::env::args().nth(1).as_deref() {
        std::process::exit(bridge::worker(&dir, a == "--probe7"));
    }
    let hidden = std::env::args().nth(1).as_deref() == Some("--tray");
    let quit = std::env::args().nth(1).as_deref() == Some("--exit-panel");
    if tray::target(quit, hidden) || quit {
        return Ok(());
    }
    let _ = profiles::seed(&dir);
    profiles::init(&dir);
    if hidden && !tray::startup() {
        return Ok(());
    }
    let mix = profiles::effective(&dir).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/rgba")).to_vec(),
                width: 64,
                height: 64,
            })
            .with_inner_size([1030., 808.])
            .with_min_inner_size([880., 530.]),
        ..Default::default()
    };
    eframe::run_native(
        "CloudPanel • HyperX Cloud III",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let mut v = egui::Visuals::dark();
            v.selection.bg_fill = C::from_rgb(28, 100, 91);
            v.widgets.inactive.bg_fill = C::from_rgb(41, 50, 65);
            v.override_text_color = Some(C::from_rgb(215, 224, 235));
            cc.egui_ctx.set_visuals(v);
            Ok(Box::new(Panel {
                studio: studio::Studio::new(&dir),
                prefs: false,
                volume: volume::level(None).ok(),
                tray_ok: tray::attach(false, cc),
                dir,
                mix,
                msg: "Hazır".into(),
                rx: None,
                state: usb::check(),
                route: route(),
                result: diagnostics::last_run(),
                last: std::time::Instant::now(),
            }))
        }),
    )
}
