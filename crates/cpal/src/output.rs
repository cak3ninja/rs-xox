use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use cpal::{ErrorKind, Stream, traits::StreamTrait};
use player::{
    output::{Output, OutputError},
    shared::Shared,
};

use crate::{device::init_device, engine::Engine};

pub struct CpalOutput {
    stream: cpal::Stream,
    shared: Arc<Shared>,
    is_playing: bool,
    failed: Arc<AtomicBool>,
    report: fn(OutputError),
}

impl CpalOutput {
    fn build_stream(
        shared: Arc<Shared>,
        report: fn(OutputError),
        failed: Arc<AtomicBool>,
    ) -> anyhow::Result<Stream> {
        let (device, config) = init_device()?;
        let mut engine = Engine::new(device, config);
        let (stream, _) = engine.build(shared.clone(), move |err| {
            let err = match err.kind() {
                ErrorKind::Xrun => return,
                ErrorKind::RealtimeDenied => OutputError::LowLatencyDenied(err.to_string()),
                _ => {
                    failed.store(true, Ordering::Release);
                    OutputError::Stream(format!("stream error: {err}"))
                }
            };

            report(err)
        })?;

        Ok(stream)
    }

    fn rebuild(&mut self, republish: &mut dyn FnMut()) -> anyhow::Result<()> {
        let stream = Self::build_stream(self.shared.clone(), self.report, self.failed.clone())?;
        self.stream = stream;
        self.is_playing = false;
        self.failed.store(false, Ordering::Release);

        republish();

        Ok(())
    }
}

impl Output for CpalOutput {
    type Error = anyhow::Error;

    fn new(shared: Arc<Shared>, report: fn(OutputError)) -> Result<Self, Self::Error> {
        let failed = Arc::new(AtomicBool::new(false));
        let stream = Self::build_stream(shared.clone(), report, failed.clone())?;

        Ok(Self {
            stream,
            shared,
            is_playing: false,
            failed,
            report,
        })
    }

    fn resume(&mut self, republish: &mut dyn FnMut()) {
        if self.failed.load(Ordering::Acquire) {
            if let Err(err) = self.rebuild(republish) {
                (self.report)(OutputError::Stream(format!("rebuild failed: {err:#}")));
            }
        }

        if self.is_playing {
            return;
        }

        match self.stream.play() {
            Ok(()) => self.is_playing = true,
            Err(err) => {
                (self.report)(OutputError::Stream(format!("play failed: {err}")));
                match self.rebuild(republish) {
                    Ok(()) => self.is_playing = self.stream.play().is_ok(),
                    Err(err) => {
                        (self.report)(OutputError::Stream(format!("rebuild failed: {err:#}")))
                    }
                }
            }
        }
    }

    fn pause(&mut self) {
        let res = self.stream.pause();
        if let Some(err) = res.err() {
            (self.report)(OutputError::Stream(format!("pause failed: {err}")))
        }
        self.is_playing = false;
    }

    fn seed() -> u32 {
        rand::random()
    }
}
