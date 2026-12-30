//! Cloud III capture-only stereo VST. No external dependencies or I/O.
use std::f32::consts::TAU;
use std::ffi::{c_char, c_void};
const N: usize = 256;
const H: usize = N / 2;
type Complex = [f32; 2];
struct Cleaner {
    ring: [f32; N],
    out: [f32; H],
    tail: [f32; H],
    window: [f32; N],
    roots: [Complex; H],
    gain: [f32; H + 1],
    pos: usize,
    peak: f32,
    prior: f32,
}
impl Cleaner {
    fn new() -> Self {
        Self {
            ring: [0.; N],
            out: [0.; H],
            tail: [0.; H],
            window: std::array::from_fn(|i| (TAU * (i as f32 + 0.5) / (2 * N) as f32).sin()),
            roots: std::array::from_fn(|i| {
                let (s, c) = (-TAU * i as f32 / N as f32).sin_cos();
                [c, s]
            }),
            gain: [0.; H + 1],
            pos: 0,
            peak: 0.,
            prior: 0.,
        }
    }
    fn fft(&self, x: &mut [Complex; N], inverse: bool) {
        for i in 0..N {
            let j = i.reverse_bits() >> (usize::BITS - N.trailing_zeros());
            if i < j {
                x.swap(i, j)
            }
        }
        let mut m = 2;
        while m <= N {
            for block in x.chunks_exact_mut(m) {
                for i in 0..m / 2 {
                    let [c, s] = self.roots[i * (N / m)];
                    let s = if inverse { -s } else { s };
                    let [a, b] = block[i];
                    let [u, v] = block[i + m / 2];
                    let (r, t) = (u * c - v * s, v * c + u * s);
                    block[i] = [a + r, b + t];
                    block[i + m / 2] = [a - r, b - t];
                }
            }
            m *= 2;
        }
    }
    fn block(&mut self) {
        // Measured uncorrelated noise: +/- 1/32 in each channel, even during digital silence.
        // Bypass FFT on silent frames. Preserve the previous overlap to avoid clicking.
        if self.peak.max(self.prior) < 0.0316 {
            self.out = self.tail;
            self.tail.fill(0.);
            self.gain.fill(0.);
        } else {
            let mut x = std::array::from_fn(|i| [self.ring[i] * self.window[i], 0.]);
            self.fft(&mut x, false);
            // Per-bin noise power of the windowed two-channel average.
            let floor = (H as f32) / (6. * 32. * 32.);
            for i in 0..=H {
                let p = x[i][0] * x[i][0] + x[i][1] * x[i][1];
                let mut g = (1. - 3.8 * floor / p.max(1e-12)).clamp(0., 1.);
                if i == 0 || i > 68 {
                    g = 0.;
                }
                self.gain[i] = g.max(self.gain[i] * 0.47);
                x[i] = x[i].map(|v| v * self.gain[i]);
                if i > 0 && i < H {
                    x[N - i] = [x[i][0], -x[i][1]];
                }
            }
            self.fft(&mut x, true);
            for i in 0..H {
                self.out[i] = self.tail[i] + x[i][0] * self.window[i] / N as f32;
                self.tail[i] = x[i + H][0] * self.window[i + H] / N as f32;
            }
        }
        self.ring.copy_within(H.., 0);
        self.prior = self.peak;
        self.peak = 0.;
    }
    fn sample(&mut self, l: f32, r: f32) -> f32 {
        let y = self.out[self.pos];
        let l = if l.is_finite() { l.clamp(-1., 1.) } else { 0. };
        let r = if r.is_finite() { r.clamp(-1., 1.) } else { 0. };
        self.peak = self.peak.max(l.abs()).max(r.abs());
        self.ring[H + self.pos] = 0.5 * (l + r);
        self.pos += 1;
        if self.pos == H {
            self.pos = 0;
            self.block();
        }
        y.clamp(-0.98, 0.98)
    }
}
type Audio = unsafe extern "C" fn(*mut Effect, *const *const f32, *const *mut f32, i32);
#[repr(C)]
pub struct Effect {
    magic: i32,
    dispatcher: unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize,
    process: Audio,
    set: unsafe extern "C" fn(*mut Effect, i32, f32),
    get: unsafe extern "C" fn(*mut Effect, i32) -> f32,
    programs: i32,
    params: i32,
    inputs: i32,
    outputs: i32,
    flags: i32,
    reserved: [isize; 2],
    delay: i32,
    qualities: [i32; 2],
    ratio: f32,
    object: *mut c_void,
    user: *mut c_void,
    uid: i32,
    version: i32,
    replace: Audio,
    double: usize,
    future: [u8; 56],
}
#[repr(C)]
struct Plugin {
    effect: Effect,
    clean: Cleaner,
}
unsafe extern "C" fn process(
    p: *mut Effect,
    ins: *const *const f32,
    outs: *const *mut f32,
    n: i32,
) {
    if p.is_null() || ins.is_null() || outs.is_null() || n <= 0 {
        return;
    }
    let l = *ins;
    let r = *ins.add(1);
    let a = *outs;
    let b = *outs.add(1);
    if l.is_null() || r.is_null() || a.is_null() || b.is_null() {
        return;
    }
    let clean = &mut (*p.cast::<Plugin>()).clean;
    for i in 0..n as usize {
        let v = clean.sample(*l.add(i), *r.add(i));
        *a.add(i) = v;
        *b.add(i) = v;
    }
}
unsafe extern "C" fn set(_: *mut Effect, _: i32, _: f32) {}
unsafe extern "C" fn get(_: *mut Effect, _: i32) -> f32 {
    0.
}
unsafe extern "C" fn dispatch(
    p: *mut Effect,
    op: i32,
    _: i32,
    v: isize,
    ptr: *mut c_void,
    _: f32,
) -> isize {
    if p.is_null() {
        return 0;
    }
    match op {
        0 => 1,
        1 => {
            drop(Box::from_raw(p.cast::<Plugin>()));
            1
        }
        12 if v == 0 => {
            (*p.cast::<Plugin>()).clean = Cleaner::new();
            1
        }
        5 | 45 | 47 | 48 if !ptr.is_null() => {
            let name = if op == 47 {
                c"CloudPanel"
            } else {
                c"CloudVoice"
            };
            std::ptr::copy_nonoverlapping(
                name.as_ptr(),
                ptr.cast::<c_char>(),
                name.to_bytes_with_nul().len(),
            );
            1
        }
        35 => 1,
        49 => 1000,
        52 => N as isize,
        58 => 2400,
        _ => 0,
    }
}
#[no_mangle]
pub extern "C" fn VSTPluginMain(_: *const c_void) -> *mut Effect {
    let effect = Effect {
        magic: 0x56737450,
        dispatcher: dispatch,
        process,
        set,
        get,
        programs: 1,
        params: 0,
        inputs: 2,
        outputs: 2,
        flags: 16,
        reserved: [0; 2],
        delay: N as i32,
        qualities: [0; 2],
        ratio: 1.,
        object: std::ptr::null_mut(),
        user: std::ptr::null_mut(),
        uid: 0x434C5631,
        version: 1000,
        replace: process,
        double: 0,
        future: [0; 56],
    };
    Box::into_raw(Box::new(Plugin {
        effect,
        clean: Cleaner::new(),
    }))
    .cast()
}
#[cfg(test)]
#[test]
fn silence_and_voice() {
    let mut c = Cleaner::new();
    let mut seed = 17u32;
    let mut rnd = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed as i32 as f32 / 2147483648.) / 32.
    };
    for i in 0..48000 {
        let v = if (12000..36000).contains(&i) {
            0.08 * (TAU * i as f32 / 32.).sin()
        } else {
            0.
        };
        let y = c.sample(v + rnd(), v + rnd());
        if i < 12000 || i > 37000 {
            assert_eq!(y, 0.)
        }
        if (13000..36000).contains(&i) {
            assert!((y - v).abs() < 0.04);
        }
    }
}
