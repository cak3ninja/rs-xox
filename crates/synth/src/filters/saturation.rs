use crate::primitives::Signal;

pub struct Saturation {
    drive: f32,
}

impl Saturation {
    pub fn new(drive: f32) -> Self {
        Self { drive }
    }

    pub fn process(&self, x: f32) -> f32 {
        (x * self.drive).tanh() / self.drive.tanh()
    }
}

pub struct Sat<S: Signal> {
    input: S,
    sat: Saturation,
}

impl<S: Signal> Sat<S> {
    pub fn new(input: S, drive: f32) -> Self {
        Self {
            input,
            sat: Saturation::new(drive),
        }
    }
}

impl<S: Signal> Signal for Sat<S> {
    fn next(&mut self) -> f32 {
        let x = self.input.next();
        self.sat.process(x)
    }

    fn is_done(&self) -> bool {
        self.input.is_done()
    }
}
