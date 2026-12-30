use std::{
    fs,
    io::{self, Write},
    path::Path,
};
pub const ROOT: &str = r"C:\Program Files\EqualizerAPO\config";
pub const FREQ: [i32; 10] = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
// Gains are stored in tenths of a decibel.
pub const PRESETS: [(&str, [i32; 10]); 10] = [
    ("Düz", [0; 10]),
    ("FPS", [-40, -30, -20, -20, 0, 20, 30, 30, 10, 0]),
    ("Müzik", [20, 30, 10, 0, -10, 0, 10, 10, 20, 10]),
    ("Konuşma", [-60, -50, -30, -10, 10, 30, 30, 10, 0, -20]),
    ("Bas", [40, 50, 30, 10, 0, 0, 0, 0, 0, 0]),
    ("Janice", [32, 19, 7, 5, 9, 37, 55, 30, 0, 0]),
    ("Vincent • R6", [0, -30, -30, 0, 0, 0, 0, 0, 0, 0]),
    ("CS2", [-20, 0, 0, -10, -20, -10, 10, 10, 10, 0]),
    ("Tarkov", [-10, -5, 0, -10, -5, 5, 15, 10, -5, -5]),
    ("MW4", [-15, -15, -20, -15, -5, 5, 15, 20, 5, -5]),
];
#[derive(PartialEq, Debug, Clone)]
pub struct Mix {
    pub fx: crate::effects::Fx,
    pub eq: [i32; 10],
    pub space: i32,
    pub width: i32,
    pub trim: i32,
    pub surround: bool,
    pub distance: i32,
    pub bass: i32,
    pub clarity: i32,
    pub balance: i32,
    pub swap: bool,
    pub pre: bool,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            fx: Default::default(),
            space: 0,
            width: 70,
            distance: 35,
            surround: false,
            pre: false,
            eq: [0; 10],
            bass: 0,
            clarity: 0,
            trim: 0,
            balance: 0,
            swap: false,
        }
    }
}
impl Mix {
    pub fn headroom(&self) -> i32 {
        self.trim
            - ((*self.eq.iter().max().unwrap()).max(0) + 9) / 10
            - self.bass
            - self.clarity
            - if self.surround || self.space > 0 {
                1
            } else {
                0
            }
    }
    // Render three symmetric speaker pairs. Head shadow on the far ear,
    // interaural delays, and a direction-specific notch on the back pair.
    pub fn spatial(&self) -> String {
        let mut s = String::new();
        let width = self.width as f64 / 100.;
        let room = self.distance as f64 / 100.;

        let mut left = String::new();
        let mut right = String::new();
        s += "If: inputChannelCount == 8\n";
        // Windows WAVEFORMATEXTENSIBLE 7.1: FL FR FC LFE BL BR SL SR.
        let ids = if self.swap {
            [5, 6, 7, 8]
        } else {
            [7, 8, 5, 6]
        };
        s += &format!(
            "Copy: FLX=1 FRX=2 CX=3 SUBX=4 SLX={} SRX={} BLX={} BRX={}\n",
            ids[0], ids[1], ids[2], ids[3]
        );
        s += "ElseIf: inputChannelCount == 2\n";
        // Decorrelate L-R ambience. A mono signal never creates phantom rear energy.
        s+="Copy: FLX=L FRX=R CX=0.5*L+0.5*R SUBX=0.5*L+0.5*R SLX=0.5*L+-0.5*R SRX=0.5*R+-0.5*L BLX=0.5*L+-0.5*R BRX=0.5*R+-0.5*L\n";
        s+="Channel: SLX SRX BLX BRX\nFilter: ON HP Fc 160 Hz Q 0.707\nChannel: SLX SRX\nDelay: 3.2 ms\nChannel: BLX BRX\nDelay: 8.1 ms\nEndIf:\n";
        s+="If: (inputChannelCount == 2) || (inputChannelCount == 8)\nChannel: SUBX\nFilter: ON LP Fc 110 Hz Q 0.707\nChannel: BLX BRX\nFilter: ON PK Fc 6700 Hz Gain -7 dB Q 1.4\nFilter: ON LP Fc 10500 Hz Q 0.707\n";
        for (tag, lag, hz, level, delay) in [
            ("F", 0.29, 3900, 1., 0.),
            ("S", 0.65, 1750, 0.80, 1.3),
            ("B", 0.48, 2300, 0.72, 2.8),
        ] {
            let gain = if tag == "F" {
                level
            } else {
                level * (0.5 + 0.5 * width)
            };
            let far = gain * (0.5 - 0.27 * width);
            if delay > 0. {
                s += &format!(
                    "Channel: {tag}LX {tag}RX\nDelay: {:.3} ms\n",
                    delay * (0.4 + 2.6 * room)
                );
            }
            s+=&format!("Copy: {tag}LF={tag}LX {tag}RF={tag}RX\nChannel: {tag}LF {tag}RF\nFilter: ON LP Fc {hz} Hz Q 0.707\nDelay: {:.3} ms\n",lag*(0.55+0.55*width));
            left += &format!("{gain:.4}*{tag}LX+{far:.4}*{tag}RF+");
            right += &format!("{gain:.4}*{tag}RX+{far:.4}*{tag}LF+");
        }
        s += "Channel: L R\nIf: inputChannelCount == 8\n";
        s+=&format!("Copy: L={left}0.707*CX+0.32*SUBX R={right}0.707*CX+0.32*SUBX 3=0.0 4=0.0 5=0.0 6=0.0 7=0.0 8=0.0\nPreamp: -14 dB\nElse:\nCopy: L={left}0.22*CX+0.09*SUBX R={right}0.22*CX+0.09*SUBX\nPreamp: -8 dB\nEndIf:\nEndIf:\nChannel: all\n");
        s
    }
    pub fn config(&self) -> String {
        if self.fx.on(128) {
            let mut flat = self.clone();
            flat.eq = [0; 10];
            flat.fx.flags &= !128;
            return flat.config();
        }
        if self == &Mix::default() {
            return "# Cloud III flat pass-through\n".into();
        }
        let mut s = format!("Device: {}\n", crate::devices::Port::Headphones.guid());
        if self.surround {
            if self.pre {
                s += "Stage: pre-mix\n";
            }
            s += &self.spatial();
            if self.pre {
                s += "Stage: post-mix\n";
            }
        }
        s += &format!("Channel: L R\nPreamp: {} dB\n", self.headroom());
        if self.eq != [0; 10] {
            s += "GraphicEQ: ";
            s += &FREQ
                .iter()
                .zip(self.eq)
                .map(|(f, g)| format!("{f} {:.1}", g as f64 / 10.))
                .collect::<Vec<_>>()
                .join("; ");
            s.push('\n')
        }
        if self.bass > 0 {
            s += &format!("Filter: ON PK Fc 85 Hz Gain {} dB Q 0.72\n", self.bass)
        }
        if self.clarity > 0 {
            s += &format!("Filter: ON PK Fc 2700 Hz Gain {} dB Q 0.9\n", self.clarity)
        }
        if self.space > 0 && !self.surround {
            let x = self.space as f64 * 0.0025;
            s+=&format!("Copy: XL=L XR=R\nChannel: XL XR\nFilter: ON LP Fc 1600 Hz Q 0.707\nDelay: 0.32 ms\nChannel: L R\nCopy: L={:.4}*L+{x:.4}*XR R={:.4}*R+{x:.4}*XL\n",1.-x,1.-x)
        }
        if self.balance != 0 {
            s += &format!(
                "Channel: {}\nPreamp: -{} dB\n",
                if self.balance > 0 { "L" } else { "R" },
                self.balance.abs()
            )
        }
        s += "Channel: all\nDevice: all\n";
        s
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension(format!("{}.pending", std::process::id()));
        fs::write(
            &tmp,
            format!(
                "{} {} {} {} {} {} {} {} {} {} {}",
                self.space,
                self.trim,
                self.eq.map(|v| v.to_string()).join(" "),
                self.surround as u8,
                self.distance,
                self.bass,
                self.clarity,
                self.balance,
                self.swap as u8,
                self.pre as u8,
                format!(
                    "{} {} {} {}",
                    self.width, self.fx.flags, self.fx.elevation, self.fx.amount
                )
            ),
        )?;
        fs::rename(tmp, path)
    }
    pub fn load(path: &Path) -> Option<Self> {
        if fs::metadata(path).ok()?.len() > 2048 {
            return None;
        }
        let raw = fs::read_to_string(path).ok()?;
        let mut v = raw
            .split_whitespace()
            .map(str::parse::<i32>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if v.len() == 12 {
            for x in &mut v[2..] {
                *x = x.checked_mul(10)?
            }
            v.extend([0, 35, 0, 0, 0, 0, 0, 70])
        }
        if v.len() == 20 {
            v.extend([0, 0, 50]);
        }
        if v.len() != 23
            || !(0..=255).contains(&v[20])
            || !(-30..=45).contains(&v[21])
            || !(0..=100).contains(&v[22])
            || !(0..=100).contains(&v[19])
            || !(0..=100).contains(&v[0])
            || !(-18..=6).contains(&v[1])
            || v[2..12].iter().any(|x| !(-120..=120).contains(x))
            || !(0..=1).contains(&v[12])
            || !(0..=100).contains(&v[13])
            || !(0..=6).contains(&v[14])
            || !(0..=6).contains(&v[15])
            || !(-12..=12).contains(&v[16])
            || !(0..=1).contains(&v[17])
            || !(0..=1).contains(&v[18])
        {
            return None;
        }
        Some(Self {
            fx: crate::effects::Fx {
                flags: v[20],
                elevation: v[21],
                amount: v[22],
            },
            space: v[0],
            trim: v[1],
            eq: v[2..12].try_into().ok()?,
            surround: v[12] == 1,
            distance: v[13],
            bass: v[14],
            clarity: v[15],
            balance: v[16],
            swap: v[17] == 1,
            pre: v[18] == 1,
            width: v[19],
        })
    }
}

pub fn apply(dir: &Path, config: &str) -> io::Result<()> {
    let root = dir.join("config.txt");
    let text = fs::read_to_string(&root)?;
    let line = "Include: CloudIII-Panel.txt";
    let linked = text.lines().any(|l| l.trim().eq_ignore_ascii_case(line));
    let profile = dir.join("CloudIII-Panel.txt");
    if !linked {
        if profile.exists() {
            return Err(io::Error::other("Aynı adlı başka bir profil var"));
        }
        let backup = dir.join("config.before-cloudiii.txt");
        if !backup.exists() {
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(backup)?
                .write_all(text.as_bytes())?;
        }
    }
    let tmp = dir.join("CloudIII-Panel.tmp");
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?
        .write_all(config.as_bytes())?;
    if let Err(e) = fs::rename(&tmp, &profile) {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    if !linked {
        if let Err(e) = fs::OpenOptions::new()
            .append(true)
            .open(root)
            .and_then(|mut f| write!(f, "\r\n{line}\r\n"))
        {
            let _ = fs::remove_file(profile);
            return Err(e);
        }
    }
    Ok(())
}
#[test]
fn profile_test() {
    let dir = std::env::temp_dir().join(format!("cloudtest-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let p = dir.join("config.txt");
    fs::write(&p, "# old").unwrap();
    let mut m = Mix::default();
    assert!(!m.config().contains("Delay"));
    m.space = 80;
    m.eq[1] = 50;
    assert_eq!(m.headroom(), -6);
    let save = dir.join("mix");
    m.save(&save).unwrap();
    assert_eq!(Mix::load(&save), Some(m.clone()));
    for _ in 0..2 {
        apply(&dir, &m.config()).unwrap()
    }
    assert_eq!(
        fs::read_to_string(&p).unwrap().matches("Include:").count(),
        1
    );
    assert_eq!(
        fs::read_to_string(dir.join("config.before-cloudiii.txt")).unwrap(),
        "# old"
    );
    assert!(fs::read_to_string(dir.join("CloudIII-Panel.txt"))
        .unwrap()
        .contains("Delay: 0.32"));
    apply(&dir, "# off").unwrap();
    assert_eq!(
        fs::read_to_string(dir.join("CloudIII-Panel.txt")).unwrap(),
        "# off"
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn modes_and_migration() {
    let path = std::env::temp_dir().join(format!("cloud-migrate-{}.txt", std::process::id()));
    fs::write(&path, "25 -3 1 2 3 4 5 6 -7 8 9 10").unwrap();
    let mut m = Mix::load(&path).unwrap();
    assert_eq!(m.eq[6], -70);
    assert!(m.config().contains("Delay: 0.32"));
    m.eq = PRESETS[5].1;
    m.surround = true;
    m.distance = 45;
    m.width = 80;
    m.bass = 2;
    m.balance = -3;
    m.clarity = 1;
    let s = m.config();
    assert!(s.contains("31 3.2"));
    assert!(s.contains("SLX=7"));
    assert!(s.contains("Channel: R\nPreamp: -3 dB"));
    assert!(!s.contains("Stage: pre-mix"));
    assert_eq!(m.headroom(), -13);
    m.pre = true;
    m.swap = true;
    assert!(m.config().contains("SLX=5"));
    assert!(m.config().contains("Stage: pre-mix"));
    m.save(&path).unwrap();
    assert_eq!(Mix::load(&path), Some(m));
    fs::remove_file(path).unwrap();
}

#[test]
fn positive_gain_is_bounded() {
    let path = std::env::temp_dir().join(format!("cloud13-gain-{}.txt", std::process::id()));
    let mut m = Mix::default();
    m.trim = 6;
    m.save(&path).unwrap();
    assert_eq!(Mix::load(&path), Some(m.clone()));
    assert!(m.config().contains("Preamp: 6 dB"));
    m.trim = 7;
    m.save(&path).unwrap();
    assert!(Mix::load(&path).is_none());
    fs::remove_file(path).unwrap();
}
