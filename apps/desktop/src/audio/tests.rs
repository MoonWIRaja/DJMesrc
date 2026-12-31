//! Runs the real engine into a virtual output, so no speaker or sound card is needed.
use super::*;
use std::{f32::consts::TAU, io::Write, time::Instant};

const LEFT_HZ: f32 = 440.0;
const RIGHT_HZ: f32 = 1000.0;

struct Desk {
    service: AudioService,
    bus: SharedBus,
    output: rodio::mixer::MixerSource,
    channels: u16,
    rate: u32,
}

impl Desk {
    fn new(channels: u16, rate: u32) -> Self {
        let (service, bus, _) = AudioService::start(2, 48000).unwrap();
        service.output.set(Ok("Speakers".into()));
        let output = connect(&bus, channels, rate);
        Self {
            service,
            bus,
            output,
            channels,
            rate,
        }
    }

    fn move_to(&mut self, channels: u16, rate: u32) {
        self.output = connect(&self.bus, channels, rate);
        (self.channels, self.rate) = (channels, rate);
    }

    /// Plays in real time and returns the first speaker's samples.
    fn listen(&mut self, ms: u64) -> Vec<f32> {
        let start = Instant::now();
        let mut heard = Vec::new();
        for step in 1..=ms / 10 {
            for _ in 0..self.rate / 100 {
                heard.push(self.output.next().unwrap());
                for _ in 1..self.channels {
                    self.output.next().unwrap();
                }
            }
            let due = Duration::from_millis(step * 10);
            thread::sleep(due.saturating_sub(start.elapsed()));
        }
        heard
    }

    /// Level of the left and right deck's tone in the output.
    fn levels(&mut self) -> (f32, f32) {
        self.listen(150);
        let heard = self.listen(200);
        (
            tone_level(&heard, LEFT_HZ, self.rate),
            tone_level(&heard, RIGHT_HZ, self.rate),
        )
    }
}

/// Opens a virtual output the way the app opens a real one.
fn connect(bus: &SharedBus, channels: u16, rate: u32) -> rodio::mixer::MixerSource {
    let (input, output) = mixer(channels, rate);
    input.add(output::BusTap::new(bus.clone()));
    output
}

fn tone_level(samples: &[f32], hz: f32, rate: u32) -> f32 {
    let (mut re, mut im) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        let angle = TAU * hz * index as f32 / rate as f32;
        re += sample * angle.cos();
        im += sample * angle.sin();
    }
    2.0 * (re * re + im * im).sqrt() / samples.len() as f32
}

fn tone_file(name: &str, hz: f32, channels: u16, rate: u32) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "djmesrc-test-{}-{name}-{channels}-{rate}.wav",
        std::process::id()
    ));
    let mut data = Vec::new();
    for frame in 0..rate * 6 {
        let value = (0.4 * (TAU * hz * frame as f32 / rate as f32).sin() * 32767.0) as i16;
        for _ in 0..channels {
            data.extend(value.to_le_bytes());
        }
    }
    let mut file = File::create(&path).unwrap();
    file.write_all(b"RIFF").unwrap();
    file.write_all(&(36 + data.len() as u32).to_le_bytes())
        .unwrap();
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0").unwrap();
    file.write_all(&channels.to_le_bytes()).unwrap();
    file.write_all(&rate.to_le_bytes()).unwrap();
    file.write_all(&(rate * channels as u32 * 2).to_le_bytes())
        .unwrap();
    file.write_all(&(channels * 2).to_le_bytes()).unwrap();
    file.write_all(b"\x10\0data").unwrap();
    file.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
    file.write_all(&data).unwrap();
    path
}

fn check_both_decks(output: (u16, u32), left: (u16, u32), right: (u16, u32), first: DeckId) {
    let label = format!("output {output:?}, left {left:?}, right {right:?}, {first:?} first");
    let left_file = tone_file(&format!("{output:?}{first:?}l"), LEFT_HZ, left.0, left.1);
    let right_file = tone_file(&format!("{output:?}{first:?}r"), RIGHT_HZ, right.0, right.1);
    let mut desk = Desk::new(output.0, output.1);
    let audio = desk.service.clone();
    for (id, path) in [(DeckId::Left, &left_file), (DeckId::Right, &right_file)] {
        audio.load(id, path.clone()).unwrap();
        audio.volume(id, 0.72);
        audio.looping(id, false);
    }
    let second = if first == DeckId::Left {
        DeckId::Right
    } else {
        DeckId::Left
    };

    desk.listen(100);
    audio.control(first, DeckAction::Play).unwrap();
    let (a, b) = desk.levels();
    let (on, off) = if first == DeckId::Left {
        (a, b)
    } else {
        (b, a)
    };
    assert!(on > 0.2 && off < 0.02, "first deck alone: {a} {b}, {label}");

    audio.control(second, DeckAction::Play).unwrap();
    let (a, b) = desk.levels();
    assert!(a > 0.2 && b > 0.2, "both decks: {a} {b}, {label}");

    audio.control(first, DeckAction::Stop).unwrap();
    audio.control(first, DeckAction::Play).unwrap();
    audio.seek(second, 1000).unwrap();
    let (a, b) = desk.levels();
    assert!(a > 0.2 && b > 0.2, "after stop and seek: {a} {b}, {label}");
    let _ = std::fs::remove_file(left_file);
    let _ = std::fs::remove_file(right_file);
}

#[test]
fn both_decks_are_heard_together() {
    // Usual Windows outputs: stereo, 7.1 and a mono Bluetooth headset.
    let outputs = [(2, 48000), (2, 44100), (2, 192000), (8, 48000), (1, 16000)];
    let files = [
        ((2, 44100), (2, 44100)),
        ((2, 44100), (2, 48000)),
        ((2, 48000), (1, 44100)),
        ((1, 22050), (2, 48000)),
    ];
    let mut runs = Vec::new();
    for output in outputs {
        for (left, right) in files {
            for first in [DeckId::Left, DeckId::Right] {
                runs.push(thread::spawn(move || {
                    check_both_decks(output, left, right, first)
                }));
            }
        }
        for run in runs.drain(..) {
            run.join().unwrap();
        }
    }
}

#[test]
fn blend_at_one_end_silences_the_other_deck() {
    let left_file = tone_file("blend-l", LEFT_HZ, 2, 44100);
    let right_file = tone_file("blend-r", RIGHT_HZ, 2, 44100);
    let mut desk = Desk::new(2, 48000);
    let audio = desk.service.clone();
    audio.load(DeckId::Left, left_file.clone()).unwrap();
    audio.load(DeckId::Right, right_file.clone()).unwrap();
    audio.control(DeckId::Left, DeckAction::Play).unwrap();
    audio.control(DeckId::Right, DeckAction::Play).unwrap();
    for (blend, left_on, right_on) in [(0.0, true, false), (1.0, false, true), (0.5, true, true)] {
        audio.crossfade(blend);
        let (a, b) = desk.levels();
        assert_eq!(
            (a > 0.2, b > 0.2),
            (left_on, right_on),
            "blend {blend}: {a} {b}"
        );
        println!("blend {blend}: left {a:.3} right {b:.3}");
    }
    let _ = std::fs::remove_file(left_file);
    let _ = std::fs::remove_file(right_file);
}

#[test]
fn music_carries_on_when_the_output_changes() {
    let left_file = tone_file("move-l", LEFT_HZ, 2, 44100);
    let right_file = tone_file("move-r", RIGHT_HZ, 2, 48000);
    let mut desk = Desk::new(2, 48000);
    let audio = desk.service.clone();
    audio.load(DeckId::Left, left_file.clone()).unwrap();
    audio.load(DeckId::Right, right_file.clone()).unwrap();
    audio.control(DeckId::Left, DeckAction::Play).unwrap();
    audio.control(DeckId::Right, DeckAction::Play).unwrap();
    desk.levels();
    // Headphone jack, 7.1 receiver, Bluetooth headset, and back to the speakers.
    for (channels, rate) in [(2, 44100), (8, 48000), (1, 16000), (2, 48000)] {
        let before = audio.meter(DeckId::Left).position_ms;
        thread::sleep(Duration::from_millis(100));
        desk.move_to(channels, rate);
        let (a, b) = desk.levels();
        assert!(a > 0.2 && b > 0.2, "{channels} channels at {rate}: {a} {b}");
        let moved = audio.meter(DeckId::Left).position_ms - before;
        assert!((300..=450).contains(&moved), "position moved {moved} ms");
    }
    let _ = std::fs::remove_file(left_file);
    let _ = std::fs::remove_file(right_file);
}

#[test]
fn the_newest_default_device_is_used() {
    use std::cell::RefCell;
    let state = OutputState::new();
    let log = RefCell::new(Vec::new());
    let failing = RefCell::new(None);
    let flag = RefCell::new(None);
    let mut follower = output::Follower::new();
    struct Stream<'a>(&'static str, &'a RefCell<Vec<String>>);
    impl Drop for Stream<'_> {
        fn drop(&mut self) {
            self.1.borrow_mut().push(format!("close {}", self.0));
        }
    }
    let mut check = |wanted: Option<&'static str>| {
        follower.follow(wanted, &state, |device, lost| {
            if *failing.borrow() == Some(*device) {
                return Err("busy".into());
            }
            log.borrow_mut().push(format!("open {device}"));
            *flag.borrow_mut() = Some(lost);
            Ok((Stream(*device, &log), device.to_string()))
        });
        (state.get().ok(), log.take())
    };
    let some = |name: &str| Some(name.to_string());

    assert_eq!(check(None), (None, vec![]));
    assert_eq!(
        check(Some("Speakers")),
        (some("Speakers"), vec!["open Speakers".into()])
    );
    assert_eq!(check(Some("Speakers")), (some("Speakers"), vec![]));
    assert_eq!(
        check(Some("Jack")),
        (
            some("Jack"),
            vec!["close Speakers".into(), "open Jack".into()]
        )
    );
    // The same device, but its stream stopped, for example after a format change.
    flag.borrow()
        .as_ref()
        .unwrap()
        .store(true, Ordering::Relaxed);
    assert_eq!(
        check(Some("Jack")),
        (some("Jack"), vec!["close Jack".into(), "open Jack".into()])
    );
    assert_eq!(check(Some("Jack")), (some("Jack"), vec![]));
    // An output that is busy is tried again.
    *failing.borrow_mut() = Some("Speakers");
    assert_eq!(check(Some("Speakers")), (None, vec!["close Jack".into()]));
    *failing.borrow_mut() = None;
    assert_eq!(
        check(Some("Speakers")),
        (some("Speakers"), vec!["open Speakers".into()])
    );
    assert_eq!(check(None), (None, vec!["close Speakers".into()]));
}

#[test]
fn nothing_starts_without_an_output() {
    let file = tone_file("none", LEFT_HZ, 2, 44100);
    let desk = Desk::new(2, 48000);
    let audio = desk.service.clone();
    audio.output.set(Err("unplugged".into()));
    audio.load(DeckId::Left, file.clone()).unwrap();
    audio.add_sfx("horn".into(), file.clone(), 1.0).unwrap();
    assert!(audio.control(DeckId::Left, DeckAction::Play).is_err());
    assert!(audio.play_sfx("horn".into()).is_err());
    audio.output.set(Ok("Speakers".into()));
    assert!(audio.control(DeckId::Left, DeckAction::Play).is_ok());
    assert!(audio.play_sfx("horn".into()).is_ok());
    let _ = std::fs::remove_file(file);
}

/// Opens the real output of this computer and plays silence.
#[test]
#[ignore = "needs a sound card"]
fn real_output_opens() {
    let service = AudioService::new().unwrap();
    println!("output: {:?}", service.status());
    assert!(service.status().is_ok());
}
