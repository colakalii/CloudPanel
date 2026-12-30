#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fx {
    pub flags: i32,
    pub elevation: i32,
    pub amount: i32,
}
impl Default for Fx {
    fn default() -> Self {
        Self {
            flags: 0,
            elevation: 0,
            amount: 50,
        }
    }
}
impl Fx {
    pub fn on(self, n: i32) -> bool {
        self.flags & n != 0
    }
}
#[derive(Default)]
pub struct Bus {
    bass: [f32; 2],
    lo: [f32; 2],
    hi: [f32; 2],
    env: f32,
    limit: f32,
}
impl Bus {
    pub fn clean(&mut self) {
        for v in self.lo.iter_mut().chain(&mut self.hi).chain(&mut self.bass) {
            if v.abs() < 1e-20 {
                *v = 0.;
            }
        }
    }
    #[inline]
    pub fn process(&mut self, mut y: [f32; 2], fx: Fx, ceiling: f32) -> [f32; 2] {
        if fx.flags & 60 == 0 {
            return y;
        }
        let peak = y[0].abs().max(y[1].abs());
        self.env = peak.max(self.env * 0.9998 - 1e-15);
        let step = fx.amount as f32 * 0.019 * (1. - self.env * 4.).max(0.);
        let gain = if fx.on(8) {
            1.6 / (1. + 5. * self.env)
        } else {
            1.
        };
        for k in 0..2 {
            let x = y[k];
            if fx.on(4) {
                self.lo[k] += 0.12 * (x - self.lo[k]);
                self.hi[k] += 0.50 * (x - self.hi[k]);
                y[k] += step * (self.hi[k] - self.lo[k]);
            }
            if fx.on(16) {
                self.bass[k] += 0.016 * (x - self.bass[k]);
                y[k] += self.bass[k] * 0.55;
            }
            y[k] *= gain;
        }
        if fx.on(32) {
            self.limit = (self.limit * 0.99978)
                .max(y[0].abs())
                .max(y[1].abs())
                .max(ceiling);
            y = y.map(|v| v * (ceiling / self.limit));
        }
        y.map(|v| v.clamp(-0.99, 0.99))
    }
}
#[test]
fn limiter() {
    let mut b = Bus::default();
    for flags in 32..64 {
        for _ in 0..500 {
            let y = b.process(
                [1., -1.],
                Fx {
                    flags,
                    ..Default::default()
                },
                0.48,
            );
            assert!(y[0] <= 0.48001 && y[1] == -y[0]);
        }
    }
}
