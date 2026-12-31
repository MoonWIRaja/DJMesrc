//! Runs the real engine into a virtual output, so no speaker or sound card is needed.
use super::*;
use std::{f32::consts::TAU, io::Write, time::Instant};

const LEFT_HZ: f32 = 440.0;
const RIGHT_HZ: f32 = 1000.0;

struct Desk {
    service: AudioService,
    output: rodio::mixer::MixerSource,
    channels: u16,
    rate: u32,
}

impl Desk {
    fn new(channels: u16, rate: u32) -> Self {
        let (input, mut output) = mixer(channels, rate);
        input.add(Zero::new(channels, rate));
        let _ = output.next();
        for _ in 1..channels {
            let _ = output.next();
        }
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || run_engine(rx, &input, channels, rate));
        Self {
            service: AudioService {
                tx,
                unavailable: None,
            },
            output,
            channels,
            rate,
        }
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
