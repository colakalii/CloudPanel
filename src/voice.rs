use crate::{bridge::client, devices::Port::*};
use std::sync::{
    atomic::{AtomicU32, Ordering::*},
    mpsc::*,
    Arc,
};
use windows::{
    core::{Result, PCWSTR},
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::{Com::*, Threading::*},
    },
};
#[derive(Default)]
pub struct Voice {
    pub flags: u32,
    pub level: u32,
    pub gate: u32,
    pub tone: i32,
    control: Arc<AtomicU32>,
    rx: Option<Receiver<String>>,
    pub status: String,
}
impl Voice {
    pub fn new() -> Self {
        Self {
            level: 12,
            gate: 48,
            tone: 3,
            flags: 0,
            control: Default::default(),
            rx: None,
            status: String::new(),
        }
    }
    pub fn update(&mut self) {
        if let Some(Ok(msg)) = self.rx.as_ref().map(|r| r.try_recv()) {
            self.status = msg;
            self.rx = None;
            self.flags &= !3;
        }
        let bits =
            self.flags | (self.level << 8) | (self.gate << 16) | (((self.tone + 6) as u32) << 24);
        self.control.store(bits, Release);
        if self.flags & 3 != 0 && self.rx.is_none() {
            let c = self.control.clone();
            let (tx, rx) = channel();
            self.rx = Some(rx);
            self.status = "İşleme açık".into();
            std::thread::spawn(move || unsafe {
                let r = CoInitializeEx(None, COINIT_MULTITHREADED)
                    .ok()
                    .and_then(|_| {
                        let result = run(&c);
                        CoUninitialize();
                        result
                    });
                let _ = tx.send(match r {
                    Ok(()) => "Mikrofon kapalı".into(),
                    Err(e) => format!("Mikrofon yolu açılamadı • {e}"),
                });
            });
        }
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        self.control.store(0, Release);
    }
}
#[derive(Default)]
struct Filter {
    low: f32,
    band: f32,
    env: f32,
    noise: f32,
    open: f32,
    rms: f32,
    agc: f32,
    hold: usize,
}
impl Filter {
    fn frame(&mut self, x: f32, b: u32, threshold: f32, tone: f32) -> f32 {
        self.low += 0.012 * (x - self.low);
        let mut z = if b & 4 != 0 { x - self.low } else { x };
        self.env = z.abs().max(self.env * 0.9995 - 1e-15);
        if b & 4 != 0 {
            let rate = if self.env < self.noise {
                0.001
            } else {
                0.000015
            };
            self.noise += rate * (self.env.min(0.012) - self.noise);
            z *= (1. - 1.25 * self.noise / (self.env + 1e-6)).clamp(0.12, 1.);
        }
        if b & 8 != 0 {
            if self.env > threshold {
                self.hold = 4800
            }
            let target = if self.hold > 0 {
                self.hold -= 1;
                1.
            } else {
                0.
            };
            self.open += (target - self.open) * if target > 0. { 0.025 } else { 0.0008 };
            z *= self.open;
        }
        if b & 16 != 0 {
            self.band += 0.22 * (z - self.band);
            z += (z - self.band) * tone
        }
        if b & 32 != 0 {
            z *= 0.15 / (0.15 + 0.7 * (self.env - 0.15).max(0.))
        }
        if b & 64 != 0 {
            self.rms += 0.0002 * (z * z - self.rms);
            let gain = if self.rms > 0.0001 {
                (0.09 / self.rms.sqrt()).clamp(0.5, 3.)
            } else {
                1.
            };
            self.agc += 0.0001 * (gain - 1. - self.agc);
            z *= 1. + self.agc
        }
        z.clamp(-0.95, 0.95)
    }
}
struct Sink(IAudioClient, IAudioRenderClient, u32);
impl Sink {
    unsafe fn open(d: &IMMDeviceEnumerator, id: PCWSTR) -> Result<Self> {
        let c = client(d, id, 2, 0)?;
        let s = c.GetService()?;
        let n = c.GetBufferSize()?;
        c.Start()?;
        Ok(Self(c, s, n))
    }
    unsafe fn push(&self, data: &[f32], vol: f32) -> Result<()> {
        let pad = self.0.GetCurrentPadding()?;
        if pad == 0 && self.2 > 960 {
            self.1.GetBuffer(480)?;
            self.1.ReleaseBuffer(480, 2)?;
        }
        let n = (self.2 - self.0.GetCurrentPadding()?).min(data.len() as u32);
        if n > 0 {
            let p = self.1.GetBuffer(n)?.cast::<f32>();
            for i in 0..n as usize {
                let v = data[i] * vol;
                *p.add(2 * i) = v;
                *p.add(2 * i + 1) = v;
            }
            self.1.ReleaseBuffer(n, 0)?;
        }
        Ok(())
    }
}
unsafe fn run(c: &AtomicU32) -> Result<()> {
    let d: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let event = CreateEventW(None, false, false, None)?;
    let r = (|| {
        let mic = client(
            &d,
            crate::devices::Port::Microphone.ptr(),
            1,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
        )?;
        mic.SetEventHandle(event)?;
        let cap: IAudioCaptureClient = mic.GetService()?;
        let mut sinks: [Option<Sink>; 2] = [None, None];
        let mut dsp = Filter::default();
        let mut buf = [0.; 4096];
        mic.Start()?;
        loop {
            let b = c.load(Acquire);
            if b & 3 == 0 {
                break;
            }
            for i in 0..2 {
                if b & (1 << i) == 0 {
                    sinks[i] = None
                } else if sinks[i].is_none() {
                    if i == 0 && d.GetDevice(VirtualMic.ptr())?.GetState()? != DEVICE_STATE_ACTIVE {
                        return Err(windows::core::Error::new(
                            E_FAIL,
                            "NGENUITY - Microphone devre dışı",
                        ));
                    }
                    sinks[i] = Some(Sink::open(
                        &d,
                        [Mix.ptr(), crate::devices::Port::Headphones.ptr()][i],
                    )?)
                }
            }
            if WaitForSingleObject(event, 100) == WAIT_FAILED {
                return Err(windows::core::Error::from_win32());
            }
            let threshold = 10f32.powf(-(((b >> 16) & 255) as f32) / 20.);
            let tone = 10f32.powf(((b >> 24) as f32 - 6.) / 20.) - 1.;
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
                for v in [
                    &mut dsp.low,
                    &mut dsp.band,
                    &mut dsp.open,
                    &mut dsp.noise,
                    &mut dsp.rms,
                    &mut dsp.agc,
                ] {
                    if v.abs() < 1e-20 {
                        *v = 0.;
                    }
                }
                let count = (n as usize).min(buf.len());
                for i in 0..count {
                    let x = if p.is_null() || flags & 2 != 0 {
                        0.
                    } else {
                        *p.cast::<f32>().add(i)
                    };
                    buf[i] = dsp.frame(x, b, threshold, tone);
                }
                cap.ReleaseBuffer(n)?;
                let current = c.load(Acquire);
                for (i, s) in sinks.iter().enumerate() {
                    if current & (1 << i) != 0 {
                        if let Some(s) = s {
                            s.push(
                                &buf[..count],
                                if i == 0 {
                                    1.
                                } else {
                                    ((current >> 8) & 255) as f32 / 100.
                                },
                            )?;
                        }
                    }
                }
            }
        }
        mic.Stop()
    })();
    let _ = CloseHandle(event);
    r
}
#[test]
fn processing() {
    for flags in 0..128 {
        let mut f = Filter::default();
        for i in 0..12000 {
            let x = if i < 2000 {
                0.0001
            } else {
                0.7 * (i as f32 * 0.2).sin()
            };
            let y = f.frame(x, flags, 0.005, 0.4);
            assert!(y.abs() <= 0.95);
            if flags & 8 != 0 && i < 2000 {
                assert_eq!(y, 0.)
            }
        }
    }
}
#[test]
#[ignore]
fn hp_microphone() {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let d: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        for (communications, amp) in [(false, 0.06), (true, 0.06), (true, 0.006)] {
            let mut s = None;
            let input = if communications {
                use windows::core::Interface;
                let a: IAudioClient2 = d
                    .GetDevice(VirtualMic.ptr())
                    .unwrap()
                    .Activate(CLSCTX_ALL, None)
                    .unwrap();
                let props = AudioClientProperties {
                    cbSize: std::mem::size_of::<AudioClientProperties>() as u32,
                    eCategory: AudioCategory_Communications,
                    ..Default::default()
                };
                a.SetClientProperties(&props).unwrap();
                let f = a.GetMixFormat().unwrap();
                assert_eq!((*f).nChannels as u32, 2);
                a.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 500000, 0, f, None)
                    .unwrap();
                CoTaskMemFree(Some(f.cast()));
                a.cast::<IAudioClient>().unwrap()
            } else {
                client(&d, VirtualMic.ptr(), 2, 0).unwrap()
            };
            let mut active_silence = 0f32;

            let cap: IAudioCaptureClient = input.GetService().unwrap();
            input.Start().unwrap();
            let mut peak = 0f32;
            let mut power = 0f64;
            let mut matched = 0f64;
            let mut count = 0usize;
            let mut dsp = Filter::default();
            let mut idle = [0f64; 3];
            let mut number = 0;
            let mut pair = [0f64; 2];
            for t in 0..80 {
                if t == 16 {
                    s = Some(Sink::open(&d, Mix.ptr()).unwrap());
                }
                let data: [f32; 480] = std::array::from_fn(|i| {
                    dsp.frame(
                        if (26..69).contains(&t) {
                            amp * (std::f32::consts::TAU * i as f32 / 16.).sin()
                        } else {
                            0.
                        },
                        16,
                        0.005,
                        0.7,
                    )
                });
                if let Some(s) = &s {
                    s.push(&data, 1.).unwrap();
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
                while cap.GetNextPacketSize().unwrap() > 0 {
                    let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                    cap.GetBuffer(&mut p, &mut n, &mut flags, None, None)
                        .unwrap();
                    for i in 0..n as usize {
                        let v = if p.is_null() || flags & 2 != 0 {
                            0.
                        } else {
                            *p.cast::<f32>().add(2 * i)
                        };
                        if t < 15 && !p.is_null() && flags & 2 == 0 {
                            let second = *p.cast::<f32>().add(2 * i + 1);
                            for (j, q) in [v, second, (v + second) / 2.].into_iter().enumerate() {
                                idle[j] += (q as f64).powi(2);
                            }
                            number += 1;
                        }
                        if (20..25).contains(&t) {
                            active_silence = active_silence.max(v.abs());
                        }
                        peak = peak.max(v.abs());
                        power += (v as f64).powi(2);
                        let a = std::f64::consts::TAU * count as f64 / 16.;
                        pair[0] += a.sin() * v as f64;
                        pair[1] += a.cos() * v as f64;
                        count += 1;
                        if count % 480 == 0 {
                            matched += 2. * (pair[0] * pair[0] + pair[1] * pair[1]) / 480.;
                            pair = [0.; 2];
                        }
                    }
                    cap.ReleaseBuffer(n).unwrap();
                }
            }
            input.Stop().unwrap();
            println!(
                "idle dBFS {:?}",
                idle.map(|v| 10. * (v / number.max(1) as f64).log10())
            );
            println!(
                "hp mic {:?}, mix {:?}",
                crate::volume::endpoint(VirtualMic.ptr(), None, None),
                crate::volume::endpoint(Mix.ptr(), None, None)
            );
            println!(
                "HyperX capture frames {count} peak {peak} tone ratio {}",
                matched / power
            );
            println!("communications {communications} input {amp} active silence {active_silence}");
            assert!(count > 24000 && peak > amp * 0.5 && matched > power * 0.65);
            assert!(idle.iter().all(|v| *v == 0.) && active_silence == 0.);
        }
    }
}

fn voice_on() -> String {
    format!(
        "Device: {}\r\nVSTPlugin: Library CloudVoice.dll\r\nDevice: all\r\n",
        VirtualMic.guid()
    )
}
const VOICE_OFF: &str = "# CloudVoice bypass\r\n";
fn profile() -> std::path::PathBuf {
    std::path::Path::new(crate::sound::ROOT).join("CloudIII-Voice.txt")
}
pub fn clean_enabled() -> Option<bool> {
    if !std::path::Path::new(r"C:\Program Files\EqualizerAPO\VSTPlugins\CloudVoice.dll").is_file() {
        return None;
    }
    let text = std::fs::read_to_string(profile()).ok()?;
    match text.as_str() {
        v if v == voice_on() => Some(true),
        VOICE_OFF => Some(false),
        _ => None,
    }
}
pub fn set_clean(on: bool) -> std::io::Result<()> {
    if clean_enabled().is_none() {
        return Err(std::io::Error::other(
            "CloudVoice yapılandırması bulunamadı veya değiştirildi.",
        ));
    }
    let path = profile();
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(
        &tmp,
        if on {
            voice_on()
        } else {
            VOICE_OFF.to_string()
        },
    )?;
    std::fs::rename(tmp, path)
}
#[test]
fn scope() {
    assert!(voice_on().starts_with("Device: {"));
    assert_eq!(
        voice_on()
            .lines()
            .filter(|s| s.starts_with("VSTPlugin:"))
            .count(),
        1
    );
    assert!(!VOICE_OFF.contains("VSTPlugin:"));
}
