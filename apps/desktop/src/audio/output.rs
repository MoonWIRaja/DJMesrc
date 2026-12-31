//! Keeps the desk on the output that the computer uses now, for example after headphones are
//! plugged in. The decks play into a bus of their own, so they carry on when the output changes.
use super::MasterLimiter;
use rodio::{
    OutputStream, OutputStreamBuilder, Sink, Source,
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait},
    },
    mixer::MixerSource,
};
use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
    time::Duration,
};

const CHECK_EVERY: Duration = Duration::from_millis(500);
const BLOCK: usize = 256;

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The name of the output in use, or why there is none.
#[derive(Clone)]
pub struct OutputState(Arc<Mutex<Result<String, String>>>);

impl OutputState {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Err(
            "no sound output is connected".into()
        ))))
    }
    pub fn get(&self) -> Result<String, String> {
        lock(&self.0)
            .clone()
            .map_err(|error| format!("Audio output is unavailable: {error}"))
    }
    pub fn set(&self, state: Result<String, String>) {
        *lock(&self.0) = state;
    }
}

/// One end of the bus. Dropping it leaves the bus ready for the next output.
pub struct BusTap {
    bus: SharedBus,
    block: Vec<f32>,
    cursor: usize,
    channels: u16,
    sample_rate: u32,
}

pub type SharedBus = Arc<Mutex<MasterLimiter<MixerSource>>>;

impl BusTap {
    pub fn new(bus: SharedBus) -> Self {
        let (channels, sample_rate) = {
            let source = lock(&bus);
            (source.channels(), source.sample_rate())
        };
        Self {
            bus,
            block: Vec::with_capacity(BLOCK),
            cursor: 0,
            channels,
            sample_rate,
        }
    }
}

impl Iterator for BusTap {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        if self.cursor == self.block.len() {
            // Whole frames only, so left and right never swap when the output changes.
            let size = BLOCK - BLOCK % self.channels as usize;
            self.block.clear();
            self.cursor = 0;
            let mut source = lock(&self.bus);
            self.block.extend(source.by_ref().take(size));
        }
        let sample = self.block.get(self.cursor).copied()?;
        self.cursor += 1;
        Some(sample)
    }
}

impl Source for BusTap {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// `D` is a device and `S` an open stream on it.
pub struct Follower<D, S> {
    current: Option<(D, S)>,
    /// Set by the open stream when its device stops working.
    lost: Arc<AtomicBool>,
}

impl<D: PartialEq, S> Follower<D, S> {
    pub fn new() -> Self {
        Self {
            current: None,
            lost: Arc::default(),
        }
    }

    /// Moves to `wanted` when it is not the device in use, or when the stream has stopped.
    pub fn follow(
        &mut self,
        wanted: Option<D>,
        state: &OutputState,
        open: impl FnOnce(&D, Arc<AtomicBool>) -> Result<(S, String), String>,
    ) {
        let lost = self.lost.load(Ordering::Relaxed);
        if !lost && self.current.as_ref().map(|(device, _)| device) == wanted.as_ref() {
            return;
        }
        // Close the old stream first, so two outputs never share the bus.
        self.current = None;
        self.lost = Arc::default();
        let Some(device) = wanted else {
            state.set(Err("no sound output is connected".into()));
            return;
        };
        match open(&device, self.lost.clone()) {
            Ok((stream, name)) => {
                self.current = Some((device, stream));
                state.set(Ok(name));
            }
            // Tried again at the next check.
            Err(error) => state.set(Err(error)),
        }
    }
}

/// A device that can be told apart from another one.
struct Output(cpal::Device);

impl PartialEq for Output {
    #[cfg(windows)]
    fn eq(&self, other: &Self) -> bool {
        use cpal::platform::DeviceInner;
        // Compares the endpoint IDs, because two devices can have the same name.
        match (self.0.as_inner(), other.0.as_inner()) {
            (DeviceInner::Wasapi(a), DeviceInner::Wasapi(b)) => a == b,
        }
    }
    #[cfg(not(windows))]
    fn eq(&self, other: &Self) -> bool {
        self.0.name().ok() == other.0.name().ok()
    }
}

fn default_device() -> Option<Output> {
    cpal::default_host().default_output_device().map(Output)
}

/// The rate for the bus. It stays the same while the app is open, so a low-quality headset at
/// launch must not decide it.
pub fn bus_rate() -> u32 {
    default_device()
        .and_then(|device| device.0.default_output_config().ok())
        .map(|config| config.sample_rate().0)
        .filter(|rate| (44_100..=96_000).contains(rate))
        .unwrap_or(48_000)
}

fn open_stream(
    device: &cpal::Device,
    bus: &SharedBus,
    lost: Arc<AtomicBool>,
) -> Result<((Sink, OutputStream), String), String> {
    let mut stream = OutputStreamBuilder::from_device(device.clone())
        .map_err(|error| error.to_string())?
        .with_error_callback(move |error| {
            eprintln!("audio stream error: {error}");
            lost.store(true, Ordering::Relaxed);
        })
        .open_stream_or_fallback()
        .map_err(|error| error.to_string())?;
    stream.log_on_drop(false);
    let sink = Sink::connect_new(stream.mixer());
    sink.append(BusTap::new(bus.clone()));
    let name = device.name().unwrap_or_else(|_| "Default output".into());
    Ok(((sink, stream), name))
}

/// Runs until the engine has ended. `ready` hears once the first output was tried.
pub fn follow_default_output(
    bus: SharedBus,
    state: OutputState,
    engine: Arc<AtomicBool>,
    ready: Sender<()>,
) {
    let mut follower = Follower::new();
    while engine.load(Ordering::Relaxed) {
        follower.follow(default_device(), &state, |device, lost| {
            open_stream(&device.0, &bus, lost)
        });
        let _ = ready.send(());
        thread::sleep(CHECK_EVERY);
    }
}
