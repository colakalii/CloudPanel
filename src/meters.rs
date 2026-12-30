use std::{
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::Instant,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{Memory::*, Threading::*},
    },
};
#[derive(Default)]
pub struct Map(Option<MEMORY_MAPPED_VIEW_ADDRESS>, HANDLE);
impl Map {
    pub fn new() -> Self {
        unsafe {
            let h = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                256,
                w!("Local\\CloudIII.stats.v2"),
            );
            if h.is_null() {
                return Self(None, std::ptr::null_mut());
            }
            let p = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, 256);
            Self((!p.Value.is_null()).then_some(p), h)
        }
    }
    fn cell(&self, i: usize) -> Option<&AtomicU32> {
        assert!(i < 64);
        self.0
            .as_ref()
            .map(|v| unsafe { &*v.Value.cast::<AtomicU32>().add(i) })
    }
    pub fn read(&self, i: usize) -> u32 {
        self.cell(i).map_or(0, |c| c.load(Relaxed))
    }
    fn write(&self, i: usize, v: u32) {
        if let Some(c) = self.cell(i) {
            c.store(v, Relaxed)
        }
    }
    pub fn beat(&self, mask: u32) {
        self.write(1, mask);
        self.write(0, now())
    }
    pub fn recent(&self, i: usize) -> bool {
        now().wrapping_sub(self.read(i)) < 500
    }
}
fn now() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u32
}
impl Drop for Map {
    fn drop(&mut self) {
        if !self.1.is_null() {
            unsafe {
                CloseHandle(self.1);
            }
        }
        if let Some(p) = self.0.take() {
            unsafe {
                UnmapViewOfFile(p);
            }
        }
    }
}
fn cpu() -> u64 {
    unsafe {
        let mut a = std::mem::zeroed();
        let mut b = a;
        let mut k = a;
        let mut u = a;
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
        let ticks = |v: FILETIME| ((v.dwHighDateTime as u64) << 32) + v.dwLowDateTime as u64;
        ticks(k) + ticks(u)
    }
}
pub struct Meter {
    map: Map,
    buf: [f32; 512],
    n: usize,
    peaks: [f32; 8],
    mask: u32,
    last: Instant,
    base: (Instant, u64),
}
impl Meter {
    pub fn new() -> Self {
        Self {
            map: Map::new(),
            buf: [0.; 512],
            n: 0,
            peaks: [0.; 8],
            mask: 0,
            last: Instant::now(),
            base: (Instant::now(), cpu()),
        }
    }
    #[inline]
    pub fn sample(&mut self, x: &[f32], y: [f32; 2]) {
        if self.mask & 1 != 0 {
            self.buf[self.n] = (y[0] + y[1]) * 0.5;
            self.n = (self.n + 1) & 511
        }
        if self.mask & 2 != 0 {
            for i in 0..8 {
                self.peaks[i] = self.peaks[i].max(x[i].abs());
            }
        }
    }
    pub fn push(&mut self, padding: u32, drops: u64, empty: u64, corrections: u64) {
        if self.last.elapsed().as_millis() < 80 {
            return;
        }
        self.last = Instant::now();
        let mask = if self.map.recent(0) {
            self.map.read(1)
        } else {
            0
        };
        if mask & self.mask & 1 != 0 {
            for (i, x) in spectrum(&self.buf, self.n).into_iter().enumerate() {
                self.map.write(20 + i, db(x))
            }
        }
        if mask & 2 != 0 {
            for i in 0..8 {
                self.map.write(10 + i, db(self.peaks[i]))
            }
        }
        if mask & 4 != 0 {
            if self.mask & 4 == 0 {
                self.base = (Instant::now(), cpu());
                self.map.write(6, 0);
            }
            self.map.write(3, padding);
            self.map.write(4, drops as u32);
            self.map.write(5, empty as u32);
            self.map.write(7, corrections as u32);
            if self.base.0.elapsed().as_secs() >= 1 {
                let c = cpu();
                self.map.write(
                    6,
                    ((c - self.base.1) as f64 / 1000. / self.base.0.elapsed().as_secs_f64()) as u32,
                );
                self.base = (Instant::now(), c)
            }
        }
        if mask != 0 {
            self.map.write(2, now());
            self.peaks = [0.; 8];
            self.buf.fill(0.)
        }
        self.mask = mask;
    }
}
fn db(x: f32) -> u32 {
    (80. + 20. * x.max(1e-5).log10()).clamp(0., 80.) as u32
}
fn spectrum(buf: &[f32; 512], n: usize) -> [f32; 32] {
    use std::f32::consts::TAU;
    let mut a = [[0.; 2]; 512];
    for i in 0usize..512 {
        a[i.reverse_bits() >> (usize::BITS - 9)][0] =
            buf[(i + n) & 511] * (1. - (TAU * i as f32 / 512.).cos()) / 256.;
    }
    for stage in 1..=9 {
        let size = 1 << stage;
        let (s, c) = (-TAU / size as f32).sin_cos();
        for chunk in a.chunks_exact_mut(size) {
            let (mut re, mut im) = (1., 0.);
            for i in 0..size / 2 {
                let [u, v] = chunk[i];
                let j = i + size / 2;
                let [x, y] = chunk[j];
                let (r, t) = (re * x - im * y, im * x + re * y);
                chunk[i] = [u + r, v + t];
                chunk[j] = [u - r, v - t];
                (re, im) = (re * c - im * s, re * s + im * c);
            }
        }
    }
    let mut out = [0f32; 32];
    for i in 1..256 {
        let b = ((1. + i as f32 / 6.).ln() * 8.45) as usize;
        out[b] = out[b].max(a[i][0].hypot(a[i][1]));
    }
    out
}
#[test]
fn tone() {
    let a = std::array::from_fn(|i| (std::f32::consts::TAU * i as f32 / 16.).sin());
    let s = spectrum(&a, 0);
    assert!(s[15] > 0.99);
}

#[test]
fn shared_views() {
    let a = Map::new();
    let b = Map::new();
    a.write(63, 81427);
    assert_eq!(b.read(63), 81427);
    a.write(63, 0);
}
