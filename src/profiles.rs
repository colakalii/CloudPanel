use crate::{
    routing,
    sound::{self, Mix, PRESETS, ROOT},
    tray,
};
use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId},
    UI::WindowsAndMessaging::*,
};
pub fn label(i: usize) -> &'static str {
    match i {
        7 => "Counter-Strike 2",
        8 => "Escape from Tarkov",
        9 => "Modern Warfare 4 (2026) / CoD HQ",
        _ => PRESETS[i].0,
    }
}
pub fn game(name: &str) -> Option<usize> {
    match name.to_ascii_lowercase().as_str() {
        "cs2.exe" => Some(7),
        "escapefromtarkov.exe" => Some(8),
        "sp26-cod.exe" | "cod26-cod.exe" | "cod.exe" => Some(9),
        _ => None,
    }
}
fn detect(previous: Option<usize>) -> io::Result<Option<usize>> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of_val(&e) as _;
        let mut fg = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut fg);
        let mut session = 0;
        ProcessIdToSessionId(std::process::id(), &mut session);
        let mut found = None;
        let mut score = 0;
        let mut ok = Process32FirstW(snap, &mut e);
        if ok == 0 {
            let err = io::Error::last_os_error();
            CloseHandle(snap);
            return Err(err);
        }
        while ok != 0 {
            let len = e
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(e.szExeFile.len());
            if let Some(i) = game(&String::from_utf16_lossy(&e.szExeFile[..len])) {
                let mut sid = 0;
                if ProcessIdToSessionId(e.th32ProcessID, &mut sid) != 0 && sid == session {
                    let rank = if e.th32ProcessID == fg {
                        3
                    } else if previous == Some(i) {
                        2
                    } else {
                        1
                    };
                    if rank > score {
                        score = rank;
                        found = Some(i)
                    }
                }
            }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        Ok(found)
    }
}
#[derive(Default)]
struct State {
    dir: PathBuf,
    apo: PathBuf,
    auto: bool,
    seen: Option<usize>,
    active: Option<usize>,
    pending: Option<(Mix, String)>,
    msg: Option<String>,
    error: bool,
}
impl State {
    fn new(dir: &Path, apo: &Path) -> Self {
        Self {
            dir: dir.into(),
            apo: apo.into(),
            auto: dir.join("auto-games").exists(),
            ..Default::default()
        }
    }
    fn base(&self) -> Mix {
        Mix::load(&self.dir.join("mix.txt")).unwrap_or_default()
    }
    fn backup(&self) -> PathBuf {
        self.dir.join("before-game.txt")
    }
    fn dismiss(&mut self) {
        let _ = fs::remove_file(self.dir.join("game.live"));
        self.active = None;
        self.pending = None;
        let _ = fs::remove_file(self.backup());
    }
    fn restore(&mut self) -> io::Result<()> {
        if self.backup().exists() {
            let cfg = fs::read_to_string(self.backup())?;
            sound::apply(&self.apo, &cfg)?;
            self.dismiss();
            self.pending = Some((self.base(), "Önceki ses profili geri yüklendi.".into()));
        }
        Ok(())
    }
    fn change(&mut self, next: Option<usize>) -> io::Result<Option<String>> {
        if next == self.seen {
            return Ok(None);
        }
        if let Some(i) = next {
            let mut m = game_mix(&self.dir, i);
            if i == 7 && self.dir.join("smart").exists() {
                m.fx.flags |= 2;
                m.surround = false;
                m.space = 0;
            }
            if !self.backup().exists() {
                let original = fs::read_to_string(self.apo.join("CloudIII-Panel.txt"))?;
                fs::write(self.backup(), original)?;
            }
            sound::apply(
                &self.apo,
                &routing::profile(&m, self.dir.join("enabled").exists()),
            )?;
            m.save(&self.dir.join("game.live"))?;
            self.active = next;
            self.seen = next;
            let message = format!("{} profili uygulandı.", label(i));
            self.pending = Some((m, message.clone()));
            Ok(Some(message))
        } else {
            let restore = self.active.is_some();
            self.restore()?;
            self.seen = None;
            Ok(restore.then(|| "Önceki ses profili geri yüklendi.".into()))
        }
    }
    fn manual(&mut self, i: usize) -> io::Result<()> {
        let mut m = if i >= 7 {
            game_mix(&self.dir, i)
        } else {
            let mut m = self.base();
            m.eq = PRESETS[i].1;
            m
        };
        m.fx.flags &= !64;
        sound::apply(
            &self.apo,
            &routing::profile(&m, self.dir.join("enabled").exists()),
        )?;
        self.dismiss();
        m.save(&self.dir.join("mix.txt"))?;
        self.pending = Some((m, format!("{} profili uygulandı.", label(i))));
        Ok(())
    }
    fn toggle(&mut self) -> io::Result<()> {
        let path = self.dir.join("auto-games");
        if self.auto {
            self.restore()?;
            fs::remove_file(path)?
        } else {
            fs::write(path, "enabled")?
        }
        self.auto = !self.auto;
        self.seen = None;
        self.error = false;
        Ok(())
    }
}
thread_local! {static S:RefCell<State>=RefCell::new(State::default());}
pub fn init(dir: &Path) {
    S.with_borrow_mut(|s| {
        *s = State::new(dir, Path::new(ROOT));
        if let Err(e) = s.restore() {
            s.msg = Some(e.to_string())
        }
    })
}
pub fn enabled() -> bool {
    S.with_borrow(|s| s.auto)
}
pub fn current() -> Option<usize> {
    S.with_borrow(|s| {
        s.active
            .or_else(|| PRESETS.iter().position(|p| p.1 == s.base().eq))
    })
}
pub fn pending() -> Option<(Mix, String)> {
    S.with_borrow_mut(|s| s.pending.take())
}
pub fn msg() -> Option<String> {
    S.with_borrow_mut(|s| s.msg.take())
}
pub fn override_game() {
    S.with_borrow_mut(|s| s.dismiss())
}
pub fn exit() {
    S.with_borrow_mut(|s| {
        if s.restore().is_ok() {
            s.seen = None;
        }
    })
}
fn report(e: io::Error) {
    let m = format!("Profil işlemi başarısız. {e}");
    let notify = S.with_borrow_mut(|s| {
        s.msg = Some(m.clone());
        let notify = !s.error;
        s.error = true;
        notify
    });
    if notify {
        tray::balloon(&m)
    }
}
pub fn tick() {
    if !enabled() {
        return;
    }
    let previous = S.with_borrow(|s| s.seen);
    let Ok(next) = detect(previous) else { return };
    let next = next.filter(|i| !flag(&format!("skip-{i}")));
    match S.with_borrow_mut(|s| s.change(next)) {
        Ok(Some(m)) => {
            S.with_borrow_mut(|s| s.error = false);
            if !flag("quiet") {
                tray::balloon(&m)
            }
        }
        Ok(None) => (),
        Err(e) => report(e),
    }
}
pub fn select(i: usize) {
    if i < PRESETS.len() {
        if let Err(e) = S.with_borrow_mut(|s| s.manual(i)) {
            report(e)
        }
    }
}
pub fn toggle() {
    if let Err(e) = S.with_borrow_mut(|s| s.toggle()) {
        report(e)
    } else {
        tick()
    }
}
#[test]
fn profiles_restore() {
    assert_eq!(game("CS2.EXE"), Some(7));
    assert_eq!(game("EscapeFromTarkov_BE.exe"), None);
    assert_eq!(game("EscapeFromTarkov.exe"), Some(8));
    assert_eq!(game("sp26-cod.exe"), Some(9));
    assert_eq!(game("cod.exe"), Some(9));
    assert_eq!(game("codCrashHandler.exe"), None);
    let d = std::env::temp_dir().join(format!("cloud-games-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    fs::write(d.join("config.txt"), "Include: CloudIII-Panel.txt\n").unwrap();
    let file = d.join("CloudIII-Panel.txt");
    fs::write(&file, "# bypass").unwrap();
    let mut s = State::new(&d, &d);
    assert!(!s.auto);
    s.toggle().unwrap();
    assert!(State::new(&d, &d).auto);
    assert!(s.change(Some(7)).unwrap().is_some());
    assert!(s.change(Some(7)).unwrap().is_none());
    assert!(fs::read_to_string(&file).unwrap().contains("500 -2.0"));
    s.change(Some(8)).unwrap();
    s.change(None).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "# bypass");
    s.change(Some(9)).unwrap();
    s.toggle().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "# bypass");
    s.toggle().unwrap();
    s.change(Some(8)).unwrap();
    s.manual(2).unwrap();
    s.change(Some(8)).unwrap();
    s.change(None).unwrap();
    assert_eq!(s.base().eq, PRESETS[2].1);
    assert_eq!(fs::read_to_string(&file).unwrap(), s.base().config());
    fs::remove_dir_all(d).unwrap()
}

pub fn effective(d: &Path) -> Option<Mix> {
    Mix::load(&d.join("game.live")).or_else(|| Mix::load(&d.join("mix.txt")))
}
pub fn game_mix(d: &Path, i: usize) -> Mix {
    Mix::load(&d.join(format!("game-{i}.cloud"))).unwrap_or_else(|| recommended(i))
}

pub fn flag(name: &str) -> bool {
    S.with_borrow(|s| s.dir.join(name).exists())
}
pub fn bypass() {
    let r: io::Result<()> = S.with_borrow_mut(|s| {
        let mut m = effective(&s.dir).unwrap_or_default();
        m.fx.flags ^= 64;
        let off = m.fx.on(64);
        let data = if off {
            "# CloudIII bypass".into()
        } else {
            routing::profile(&m, s.dir.join("enabled").exists())
        };
        sound::apply(&s.apo, &data)?;
        m.save(&s.dir.join(if s.active.is_some() {
            "game.live"
        } else {
            "mix.txt"
        }))?;
        s.pending = Some((
            m,
            if off {
                "Efektler kapalı"
            } else {
                "Efektler açık"
            }
            .into(),
        ));
        Ok(())
    });
    if let Err(e) = r {
        report(e)
    }
}

#[test]
fn restore_fx() {
    let d = std::env::temp_dir().join(format!("cloud-2-games-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("config.txt"), "Include: CloudIII-Panel.txt\n").unwrap();
    fs::write(d.join("CloudIII-Panel.txt"), "# test").unwrap();
    let mut s = State::new(&d, &d);
    let base = Mix::default();
    base.save(&d.join("mix.txt")).unwrap();
    let mut custom = base.clone();
    custom.width = 99;
    custom.distance = 70;
    custom.fx.flags = 5;
    custom.save(&d.join("game-7.cloud")).unwrap();
    fs::write(d.join("smart"), "1").unwrap();
    s.change(Some(7)).unwrap();
    custom.fx.flags = 7;
    assert_eq!(effective(&d), Some(custom));
    s.change(None).unwrap();
    assert_eq!(effective(&d), Some(base));
    fs::remove_dir_all(d).unwrap();
}

pub fn recommended(i: usize) -> Mix {
    let mut m = Mix {
        eq: PRESETS[i].1,
        ..Default::default()
    };
    let (flags, amount, width, distance) = match i {
        7 => (2 | 32, 0, 70, 35),
        8 => (2 | 4 | 32, 15, 70, 35),
        9 => (1 | 4 | 32, 25, 68, 20),
        _ => (0, 0, 70, 35),
    };
    m.fx.flags = flags;
    m.fx.amount = amount;
    m.width = width;
    m.distance = distance;
    m
}
pub fn seed(dir: &Path) -> io::Result<()> {
    for i in 7..10 {
        let file = dir.join(format!("game-{i}.cloud"));
        if !file.exists() {
            recommended(i).save(&file)?;
        }
    }
    Ok(())
}
#[test]
fn recommendations() {
    let d = std::env::temp_dir().join(format!("cloud-seed-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    seed(&d).unwrap();
    for i in 7..10 {
        let m = Mix::load(&d.join(format!("game-{i}.cloud"))).unwrap();
        assert_eq!(m, recommended(i));
        assert!(m.fx.on(32));
        assert!(!m.fx.on(8 | 16 | 64 | 128));
        assert_ne!(m.fx.on(1), m.fx.on(2));
    }
    fs::remove_dir_all(&d).unwrap();
}
