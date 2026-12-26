use std::{fmt, sync::Arc};

use crate::shared::Shared;

pub enum OutputError {
    Stream(String),
    LowLatencyDenied(String),
}

pub trait Output: Sized {
    type Error: fmt::Display;

    fn new(shared: Arc<Shared>, report: fn(OutputError)) -> Result<Self, Self::Error>;
    fn resume(&mut self, republish: &mut dyn FnMut());
    fn pause(&mut self);
    fn seed() -> u32;
}
