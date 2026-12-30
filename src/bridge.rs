use crate::devices::Port::*;
use crate::sound::Mix;
use std::{
    collections::VecDeque,
    fs,
    path::Path,
    time::{Duration, Instant},
};
use windows::{
    core::{w, Error, Result, PCWSTR},
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::{Com::*, Threading::*},
    },
};
const NAME: PCWSTR = w!("Local\\CloudIII7Route-CloudIII");
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
pub fn running() -> bool {
    unsafe {
        OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, NAME)
            .map(Owned)
            .is_ok()
    }
}
use crate::effects::*;
struct Mixer {
    fx: Fx,
    bus: Bus,
    notch: [usize; 3],
    ceiling: f32,
    ring: [[f32; 512]; 6],
    i: usize,
    lp: [f32; 6],
    rear: [f32; 2],
    sub: f32,
    delays: [usize; 3],
    far: [usize; 3],
    gain: [f32; 3],
    cross: f32,
    swap: bool,
}
impl Mixer {
    fn new(m: &Mix) -> Self {
        let w = m.width as f32 * 0.01;
        let d = m.distance as f32 * 0.01;
        Self {
            fx: m.fx,
            bus: Bus::default(),
            notch: [4., 6., 9.]
                .map(|v| (v - m.fx.elevation as f32 * 0.065).round().max(2.) as usize),
            ceiling: 0.90 * 10f32.powf(-m.trim.max(0) as f32 / 20.),
            ring: [[0.; 512]; 6],
            i: 0,
            lp: [0.; 6],
            rear: [0.; 2],
            sub: 0.,
            delays: [0, 1, 2].map(|n| ([0., 1.3, 2.8][n] * 48. * (0.4 + 2.6 * d)).round() as usize),
            far: [0.29, 0.65, 0.48].map(|t| (t * 48. * (0.55 + 0.55 * w)).round() as usize),
            gain: [1., 0.8 * (0.5 + 0.5 * w), 0.72 * (0.5 + 0.5 * w)],
            cross: 0.50 - 0.27 * w,
            swap: m.swap,
        }
    }
    fn frame(&mut self, x: &[f32]) -> [f32; 2] {
        if self.fx.on(2 | 64) {
            let y = [
                x[0] + 0.707 * x[2] + 0.32 * x[3] + 0.6 * (x[4] + x[6]),
                x[1] + 0.707 * x[2] + 0.32 * x[3] + 0.6 * (x[5] + x[7]),
            ]
            .map(|v| (v * 0.235).clamp(-0.99, 0.99));
            return if self.fx.on(64) {
                y
            } else {
                self.bus.process(y, self.fx, self.ceiling)
            };
        }
        self.sub += 0.0143 * (x[3] - self.sub);
        let mut y = [0.707 * x[2] + 0.32 * self.sub; 2];
        let order = if self.swap {
            [0, 1, 4, 5, 6, 7]
        } else {
            [0, 1, 6, 7, 4, 5]
        };
        for k in 0..6 {
            let pair = k / 2;
            let ear = k % 2;
            let mut z = x[order[k]];
            if pair == 2 {
                self.rear[ear] += 0.57 * (z - self.rear[ear]);
                z = self.rear[ear]
            }
            let r = &mut self.ring[k];
            r[self.i] = z;
            let pos = self.i + 512 - self.delays[pair];
            let opposite = r[(pos - self.far[pair]) & 511];
            self.lp[k] += [0.4, 0.205, 0.26][pair] * (opposite - self.lp[k]);
            // Parametric pinna reflection + head shadow and interaural delay.
            let mut near = r[pos & 511];
            if self.fx.on(1) {
                let bounce = r[(pos - self.notch[pair]) & 511];
                near += [0.13, 0.21, 0.34][pair] * (bounce - near);
            }
            y[ear] += self.gain[pair] * near;
            y[1 - ear] += self.gain[pair] * self.cross * self.lp[k];
        }
        self.i = (self.i + 1) & 511;
        self.bus.process(
            y.map(|v| (v * 0.235).clamp(-0.99, 0.99)),
            self.fx,
            self.ceiling,
        )
    }
}
pub(crate) unsafe fn client(
    dev: &IMMDeviceEnumerator,
    id: PCWSTR,
    n: u16,
    flags: u32,
) -> Result<IAudioClient> {
    let c: IAudioClient = dev.GetDevice(id)?.Activate(CLSCTX_ALL, None)?;
    let fmt = c.GetMixFormat()?;
    let f = *fmt;
    let valid = f.nChannels == n
        && f.nSamplesPerSec == 48000
        && f.wBitsPerSample == 32
        && f.nBlockAlign == 4 * n
        && f.wFormatTag == 65534
        && f.cbSize >= 22
        && {
            let ex = std::ptr::read_unaligned(fmt as *const WAVEFORMATEXTENSIBLE);
            let sub = ex.SubFormat;
            sub == windows::core::GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71)
                && (n <= 2 || ex.dwChannelMask == 0x63f)
        };
    let res = if valid {
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 500000, 0, fmt, None)
    } else {
        Err(Error::new(
            E_INVALIDARG,
            format!(
                "Beklenen biçim {n} kanal 48 kHz. Bulunan {} kanal {} Hz",
                f.nChannels as u32, f.nSamplesPerSec as u64
            ),
        ))
    };
    CoTaskMemFree(Some(fmt.cast()));
    res?;
    Ok(c)
}
unsafe fn run(dir: &Path, probe: bool) -> Result<()> {
    let dev: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    if probe {
        let current = dev.GetDefaultAudioEndpoint(eRender, eMultimedia)?.GetId()?;
        let _ = fs::write(dir.join("default.txt"), current.to_string()?);
        CoTaskMemFree(Some(current.0.cast()));
    }
    let event = Owned(CreateEventW(None, false, false, None)?);
    let input = client(
        &dev,
        Spatial.ptr(),
        8,
        AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    )?;
    input.SetEventHandle(event.0)?;
    let cap: IAudioCaptureClient = input.GetService()?;
    let out = client(&dev, crate::devices::Port::Headphones.ptr(), 2, 0)?;
    let sink: IAudioRenderClient = out.GetService()?;
    let size = out.GetBufferSize()?;
    let source = if probe {
        let c = client(&dev, Spatial.ptr(), 8, 0)?;
        let stream: IAudioRenderClient = c.GetService()?;
        Some((c, stream))
    } else {
        None
    };
    let mix = crate::profiles::effective(dir).unwrap_or_default();
    let mut dsp = Mixer::new(&mix);
    let (report, rx) = std::sync::mpsc::sync_channel::<bool>(1);
    let (send, settings) = std::sync::mpsc::sync_channel::<Mix>(1);
    let folder = dir.to_owned();
    std::thread::spawn(move || {
        use std::sync::mpsc::RecvTimeoutError::*;
        let mut prior = mix;
        while probe || folder.join("enabled").is_file() {
            match rx.recv_timeout(Duration::from_millis(450)) {
                Err(Disconnected) => break,
                Err(Timeout) => (),
                Ok(active) => {
                    if !probe {
                        let _ = fs::write(
                            folder.join("route.txt"),
                            if active {
                                "7.1 aktarılıyor • 48 kHz"
                            } else {
                                "7.1 hazır • oyun bekleniyor"
                            },
                        );
                    }
                }
            }
            if let Some(m) = crate::profiles::effective(&folder) {
                if m != prior && send.try_send(m.clone()).is_ok() {
                    prior = m
                }
            }
        }
    });
    let mut queue = VecDeque::<[f32; 2]>::with_capacity(8192);
    let mut meter = crate::meters::Meter::new();
    let mut depth = 0;
    let mut last_audio = Instant::now();
    let mut corrections = 0u64;
    let mut total = 0u64;
    let mut submitted = 0u64;
    let mut peak = [0f32; 8];
    let mut stereo = [0f32; 2];
    let mut drops = 0u64;
    let mut empty = 0u64;
    let mut prev = 0;
    let mut hold = 0;
    let mut ticks = 0u64;
    let mut last = Instant::now();
    let start = last;
    let mut started = false;
    let mut sent = 0;
    input.Start()?;
    if let Some((c, _)) = &source {
        c.Start()?
    }
    if !probe {
        fs::write(dir.join("route.txt"), "7.1 hazır • 48 kHz • Cloud III").ok();
    }
    loop {
        if let Some((c, stream)) = &source {
            let n = c.GetBufferSize()? - c.GetCurrentPadding()?;
            if n > 0 {
                let buf = stream.GetBuffer(n)?;
                let slice = std::slice::from_raw_parts_mut(buf.cast::<f32>(), n as usize * 8);
                slice.fill(0.);
                for frame in slice.chunks_exact_mut(8) {
                    if sent % 48000 < 38400 {
                        frame[(sent % 48000) / 4800] =
                            if sent % 96 < 48 { 0.00003 } else { -0.00003 }
                    }
                    sent += 1;
                }
                stream.ReleaseBuffer(n, 0)?;
            }
        }
        let wait = WaitForSingleObject(event.0, if probe { 4 } else { 100 });
        if wait == WAIT_FAILED {
            return Err(Error::from_win32());
        }
        while cap.GetNextPacketSize()? > 0 {
            let mut p = std::ptr::null_mut();
            let mut frames = 0;
            let mut flags = 0;
            cap.GetBuffer(&mut p, &mut frames, &mut flags, None, None)?;
            // Flush inaudible filter tails once per packet. Subnormal samples can be costly on x86.
            for v in dsp
                .lp
                .iter_mut()
                .chain(&mut dsp.rear)
                .chain(std::iter::once(&mut dsp.sub))
            {
                if v.abs() < 1e-20 {
                    *v = 0.;
                }
            }
            dsp.bus.clean();
            let silent = flags & 2 != 0 || p.is_null();
            // Ignore silent startup packets only when restarting after a gap.
            if (!started || last_audio.elapsed().as_millis() > 45)
                && queue.is_empty()
                && (silent
                    || std::slice::from_raw_parts(p.cast::<f32>(), frames as usize * 8)
                        .iter()
                        .all(|v| *v == 0.))
            {
                cap.ReleaseBuffer(frames)?;
                continue;
            }
            for i in 0..frames as usize {
                let x = if silent {
                    &[0f32; 8][..]
                } else {
                    std::slice::from_raw_parts(p.cast::<f32>().add(i * 8), 8)
                };
                if probe {
                    for k in 0..8 {
                        peak[k] = peak[k].max(x[k].abs())
                    }
                }
                let y = dsp.frame(x);
                meter.sample(x, y);
                if probe {
                    for k in 0..2 {
                        stereo[k] = stereo[k].max(y[k].abs())
                    }
                }
                if queue.len() == 4800 {
                    queue.pop_front();
                    drops += 1
                }
                queue.push_back(y);
            }
            total += frames as u64;
            cap.ReleaseBuffer(frames)?;
        }
        if !queue.is_empty() {
            let mut padding = out.GetCurrentPadding()?;
            let gap = last_audio.elapsed().as_millis() > 45;
            last_audio = Instant::now();
            if started && padding == 0 && !gap {
                empty += 1
            }
            // Target 25 ms including the incoming packet. A restart may already contain several packets.
            if padding == 0 && size >= 1440 {
                let lead = 1200u32.saturating_sub(queue.len() as u32).min(720);
                if lead > 0 {
                    let _ = sink.GetBuffer(lead)?;
                    sink.ReleaseBuffer(lead, 2)?;
                    padding = lead;
                }
            }
            // Adjust clock drift gradually. Interpolate instead of omitting a sudden block of audio.
            let depth_now = padding as usize + queue.len();
            if depth_now > 1680 && queue.len() >= 240 {
                let adjust = ((depth_now - 1440) / 120).clamp(1, 6);
                let n = queue.len().min(480);
                let len = n - adjust;
                for i in 0..len {
                    let pos = i as f32 * (n - 1) as f32 / (len - 1) as f32;
                    let j = (pos as usize).min(n - 2);
                    let f = pos - j as f32;
                    let a = queue[j];
                    let b = queue[j + 1];
                    queue[i] = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
                }
                queue.drain(len..n);
                corrections += adjust as u64;
            }
            if padding < 360 && queue.len() > 1 && depth_now < 840 {
                let first = queue[0];
                queue.push_front(first);
            }
            ticks += 1;
            let count = (size - padding).min(queue.len() as u32);
            if count > 0 {
                let buf = sink.GetBuffer(count)?;
                let samples = std::slice::from_raw_parts_mut(buf.cast::<f32>(), count as usize * 2);
                for f in samples.chunks_exact_mut(2) {
                    f.copy_from_slice(&queue.pop_front().unwrap())
                }
                sink.ReleaseBuffer(count, if probe { 2 } else { 0 })?;
                depth = padding + count + queue.len() as u32;
                submitted += count as u64;
                if !started {
                    out.Start()?;
                    started = true
                }
            }
        }
        match settings.try_recv() {
            Ok(m) => dsp = Mixer::new(&m),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            _ => (),
        }
        if wait == WAIT_TIMEOUT {
            depth = 0;
        }
        meter.push(depth, drops, empty, corrections);
        if probe && start.elapsed() > Duration::from_millis(10500) {
            let ok =
                peak.iter().all(|p| *p > 0.) && stereo.iter().all(|p| *p > 0.) && submitted > 48000;
            fs::write(dir.join("probe.txt"),format!("pass={ok} input=8 mask=0x63f rate=48000 output=2 frames={total} submitted={submitted} drops={drops} adjusted={corrections} empty={empty} ticks={ticks} peaks={peak:?} stereo={stereo:?}")).ok();
            if !ok {
                return Err(Error::new(E_FAIL, "7.1 test"));
            }
            break;
        }
        if last.elapsed() >= Duration::from_millis(500) {
            last = Instant::now();
            if !probe {
                let active = total != prev;
                prev = total;
                let next = if active { 2 } else { 1 };
                if next != hold {
                    if report.try_send(active).is_ok() {
                        hold = next;
                    }
                }
            }
        }
    }
    let _ = input.Stop();
    let _ = out.Stop();
    Ok(())
}
pub fn worker(dir: &Path, probe: bool) -> i32 {
    unsafe {
        let Ok(_lock) = CreateMutexW(None, false, NAME).map(Owned) else {
            return 1;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return 4;
        }
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return 5;
        }
        let mut code = 0;
        while probe || dir.join("enabled").is_file() {
            match run(dir, probe) {
                Ok(()) => break,
                Err(e) => {
                    let _ = fs::write(
                        dir.join(if probe { "probe.txt" } else { "route.txt" }),
                        format!("Bağlantı bekleniyor • {e}"),
                    );
                    if probe {
                        code = 1;
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            }
        }
        CoUninitialize();
        code
    }
}
#[test]
fn direction() {
    let mut m = Mix::default();
    for k in 0..8 {
        let mut dsp = Mixer::new(&m);
        let mut x = [0.; 8];
        x[k] = 1.;
        let mut peaks = [0f32; 2];
        for _ in 0..700 {
            let y = dsp.frame(&x);
            x[k] = 0.;
            for i in 0..2 {
                peaks[i] = peaks[i].max(y[i].abs())
            }
        }
        if k == 2 || k == 3 {
            assert!(peaks[0] > 0. && peaks[0] == peaks[1])
        } else {
            assert!(peaks[k % 2] > peaks[1 - k % 2])
        }
    }
    m.swap = true;
    assert!(Mixer::new(&m).swap);
}

#[test]
#[ignore]
fn endpoints() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let d: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        for flow in [eRender, eCapture] {
            for role in [eMultimedia, eCommunications, eConsole] {
                println!(
                    "default {}",
                    d.GetDefaultAudioEndpoint(flow, role)
                        .unwrap()
                        .GetId()
                        .unwrap()
                        .to_string()
                        .unwrap()
                );
            }
            let list = d.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE).unwrap();
            for i in 0..list.GetCount().unwrap() {
                let dev = list.Item(i).unwrap();
                let c: IAudioClient = dev.Activate(CLSCTX_ALL, None).unwrap();
                let f = *c.GetMixFormat().unwrap();
                println!(
                    "{} {}ch {}Hz",
                    dev.GetId().unwrap().to_string().unwrap(),
                    f.nChannels as u32,
                    f.nSamplesPerSec as u64
                );
            }
        }
    }
}

#[test]
fn all_modes() {
    for flags in 0..128 {
        let mut m = Mix::default();
        m.fx.flags = flags;
        m.fx.elevation = 45;
        m.distance = 100;
        m.width = 100;
        for k in 0..8 {
            let mut x = [0.; 8];
            let mut d = Mixer::new(&m);
            let mut peak = 0f32;
            x[k] = 0.8;
            for _ in 0..700 {
                let y = d.frame(&x);
                x[k] = 0.;
                for v in y {
                    assert!(v.is_finite() && v.abs() <= 1.);
                    peak = peak.max(v.abs());
                }
            }
            assert!(peak > 0.);
        }
    }
}
#[test]
#[ignore]
fn benchmark() {
    for flags in [0, 61, 2] {
        let mut m = Mix::default();
        m.fx.flags = flags;
        let mut d = Mixer::new(&m);
        let t = Instant::now();
        for i in 0..4800000 {
            let v = (i % 200) as f32 * 0.004 - 0.4;
            std::hint::black_box(d.frame(std::hint::black_box(&[v; 8])));
        }
        println!(
            "100 s stereo render flags {flags}, {:?} elapsed",
            t.elapsed()
        );
    }
}
