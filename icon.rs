pub fn rgba(n: usize) -> Vec<u8> {
    let mut pixels = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let mut sum = [0u32; 4];
            for a in 0..4 {
                for b in 0..4 {
                    let x = (((4 * i + a) as f32 + 0.5) * 16. / n as f32 - 32.).abs();
                    let y = ((4 * j + b) as f32 + 0.5) * 16. / n as f32 - 32.;
                    if (x - 17.).max(0.).hypot((y.abs() - 17.).max(0.)) > 14.8 {
                        continue;
                    }
                    let arc = (x.hypot(y.min(0.)) - 19.).abs() < 2.55 && y < 7.;
                    let cup = ((x - 16.).abs() - 2.)
                        .max(0.)
                        .hypot(((y - 9.).abs() - 6.).max(0.))
                        < 3.3;
                    let bars = (x < 2.0 && (y - 4.).abs() < 11.)
                        || ((x - 6.5).abs() < 1.8 && (y - 4.).abs() < 6.);
                    let c = if arc || cup || bars {
                        [8, 24, 37]
                    } else {
                        [62, (224. - y * 0.74) as u32, (207. + y * 1.32) as u32]
                    };
                    for k in 0..3 {
                        sum[k] += c[k]
                    }
                    sum[3] += 1;
                }
            }
            for k in 0..3 {
                pixels.push((sum[k] / sum[3].max(1)) as u8)
            }
            pixels.push((sum[3] * 255 / 16) as u8);
        }
    }
    pixels
}
pub fn generate() {
    use std::{env, fs, path::PathBuf};
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for n in sizes {
        let size = 40 + n * n * 4 + n.div_ceil(32) * 4 * n;
        out.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((size as u32).to_le_bytes());
        out.extend(((6 + sizes.len() * 16 + data.len()) as u32).to_le_bytes());
        for v in [
            40,
            n as u32,
            2 * n as u32,
            0x200001,
            0,
            (4 * n * n) as u32,
            0,
            0,
            0,
            0,
        ] {
            data.extend(v.to_le_bytes())
        }
        let pix = rgba(n);
        if n == 64 {
            fs::write(dir.join("rgba"), &pix).unwrap()
        }
        for row in pix.chunks_exact(n * 4).rev() {
            for p in row.chunks_exact(4) {
                data.extend([p[2], p[1], p[0], p[3]])
            }
        }
        data.resize(data.len() + n.div_ceil(32) * 4 * n, 0);
    }
    out.extend(data);
    fs::write(dir.join("cloud.ico"), out).unwrap();
    fs::write(dir.join("cloud.rc"), "101 ICON \"cloud.ico\"\n").unwrap();
    let rc = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            let mut kits: Vec<_> = fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin")
                .ok()?
                .flatten()
                .map(|d| d.path().join(r"x64\rc.exe"))
                .filter(|p| p.exists())
                .collect();
            kits.sort();
            kits.pop()
        })
        .unwrap_or_else(|| "rc.exe".into());
    assert!(std::process::Command::new(rc)
        .current_dir(&dir)
        .args(["/nologo", "/fo", "cloud.res", "cloud.rc"])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", dir.join("cloud.res").display());
    println!("cargo:rerun-if-changed=icon.rs");
}
