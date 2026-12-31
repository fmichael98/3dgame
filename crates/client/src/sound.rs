//! Every sound of the game. Each has a name: if `assets/suoni/<name>.wav` is
//! there it is that one, otherwise it is made from numbers when the game
//! starts (noise, filters, falling tones). So recordings can take their
//! place one by one, and the game is never silent without them.

use std::path::Path;

use bevy::audio::{AudioSource, PlaybackMode, Volume};
use bevy::prelude::*;
use game_app::domain::body::Stirred;
use game_app::domain::matter::{Break, Matter};
use game_app::domain::range::RangeEvent;
use game_app::domain::rng::DetRng;
use game_app::domain::target::Part;
use game_app::domain::weapon::{Gun, Report};
use game_app::session::{Event, Struck};

use crate::config::ClientConfig;
use crate::flow::{Happened, Screen, Session, Step};

/// Samples per second.
const RATE: u32 = 44_100;

/// The sounds, ready to play.
#[derive(Resource, Debug)]
struct Sounds {
    /// By gun.
    shots: Vec<Handle<AudioSource>>,
    empty: Handle<AudioSource>,
    magazine_out: Handle<AudioSource>,
    magazine_in: Handle<AudioSource>,
    /// By way of breaking.
    impacts: Vec<(Break, Handle<AudioSource>)>,
    steel: Handle<AudioSource>,
    /// Hard, soft, hollow.
    steps: [Handle<AudioSource>; 3],
    slide: Handle<AudioSource>,
    tick: Handle<AudioSource>,
    bell: Handle<AudioSource>,
}

/// See the [module docs](self).
#[derive(Debug)]
pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Playing), make).add_systems(
            Update,
            play.in_set(Step::View).run_if(in_state(Screen::Playing)),
        );
    }
}

/// A sound being made: one number for each sample.
#[derive(Debug, Clone)]
struct Wave(Vec<f32>);

/// One of the two simplest filters: what passes is below or above a tone.
#[derive(Debug, Clone, Copy)]
enum Pass {
    Low(f32),
    High(f32),
}

impl Wave {
    fn silence(seconds: f32) -> Self {
        Self(vec![0.0; (seconds * RATE as f32) as usize])
    }

    /// Adds noise from `start` that dies away, through some filters.
    fn noise(
        mut self,
        rng: &mut DetRng,
        (start, fall): (f32, f32),
        loud: f32,
        filters: &[Pass],
    ) -> Self {
        let mut held = vec![0.0_f32; filters.len()];
        for (at, sample) in self.0.iter_mut().enumerate() {
            let time = at as f32 / RATE as f32 - start;
            if time < 0.0 {
                continue;
            }
            let mut value = rng.between(-1.0, 1.0);
            for (filter, held) in filters.iter().zip(&mut held) {
                let (Pass::Low(tone) | Pass::High(tone)) = *filter;
                let part = 1.0 - (-core::f32::consts::TAU * tone / RATE as f32).exp();
                *held += (value - *held) * part;
                value = if matches!(filter, Pass::Low(_)) {
                    *held
                } else {
                    value - *held
                };
            }
            *sample += value * loud * (-time / fall).exp() * (time * 3000.0).min(1.0);
        }
        self
    }

    /// Adds a tone that slides from one pitch to another and dies away.
    fn tone(mut self, (start, fall): (f32, f32), loud: f32, (from, to): (f32, f32)) -> Self {
        let mut turn = 0.0_f32;
        for (at, sample) in self.0.iter_mut().enumerate() {
            let time = at as f32 / RATE as f32 - start;
            if time < 0.0 {
                continue;
            }
            let pitch = to + (from - to) * (-time / (fall * 0.4)).exp();
            turn = (turn + pitch / RATE as f32).fract();
            let wave = (turn * core::f32::consts::TAU).sin();
            *sample += wave * loud * (-time / fall).exp() * (time * 2000.0).min(1.0);
        }
        self
    }

    /// As a WAV file, gently limited and as loud as asked.
    fn file(self, peak: f32) -> AudioSource {
        let squeezed: Vec<f32> = self.0.iter().map(|sample| sample.tanh()).collect();
        let highest = squeezed
            .iter()
            .fold(1e-6_f32, |high, sample| high.max(sample.abs()));
        let count = squeezed.len();
        let data: Vec<u8> = squeezed
            .iter()
            .enumerate()
            .flat_map(|(at, sample)| {
                // The last hundredth of a second closes softly: no click.
                let close = ((count - at) as f32 / 441.0).min(1.0);
                ((sample / highest * peak * close * f32::from(i16::MAX)) as i16).to_le_bytes()
            })
            .collect();
        let mut bytes = Vec::with_capacity(data.len() + 44);
        bytes.extend(b"RIFF");
        bytes.extend((data.len() as u32 + 36).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend(1u16.to_le_bytes()); // plain samples
        bytes.extend(1u16.to_le_bytes()); // one channel
        bytes.extend(RATE.to_le_bytes());
        bytes.extend((RATE * 2).to_le_bytes());
        bytes.extend(2u16.to_le_bytes());
        bytes.extend(16u16.to_le_bytes());
        bytes.extend(b"data");
        bytes.extend((data.len() as u32).to_le_bytes());
        bytes.extend(data);
        AudioSource {
            bytes: bytes.into(),
        }
    }
}

/// A shot: a crack, a thump, and the street that answers.
fn shot(rng: &mut DetRng, gun: Gun) -> AudioSource {
    let (crack, thump, tail) = match gun {
        Gun::Corso => (1.7, (150.0, 48.0), 0.34),
        Gun::Pigna => (1.4, (190.0, 70.0), 0.24),
    };
    let mut wave = Wave::silence(1.1)
        .noise(rng, (0.0, 0.012), crack, &[Pass::High(900.0)])
        .noise(
            rng,
            (0.0, 0.055),
            1.8,
            &[Pass::Low(2600.0), Pass::High(120.0)],
        )
        .tone((0.0, 0.09), 1.5, thump)
        .noise(
            rng,
            (0.004, tail),
            0.42,
            &[Pass::Low(1100.0), Pass::High(90.0)],
        );
    // Echoes from the fronts of the houses.
    for (late, loud) in [(0.075, 0.3), (0.142, 0.2), (0.231, 0.13)] {
        wave = wave.noise(
            rng,
            (late, 0.09),
            loud,
            &[Pass::Low(1500.0), Pass::High(150.0)],
        );
    }
    wave.file(0.95)
}

fn click(rng: &mut DetRng, tone: f32, loud: f32) -> Wave {
    Wave::silence(0.16)
        .noise(rng, (0.0, 0.008), 0.9 * loud, &[Pass::High(1800.0)])
        .tone((0.0, 0.018), 0.5 * loud, (tone, tone * 0.8))
        .noise(
            rng,
            (0.035, 0.012),
            0.5 * loud,
            &[Pass::High(1200.0), Pass::Low(6000.0)],
        )
}

fn impact(rng: &mut DetRng, breaks: Break) -> AudioSource {
    let wave = Wave::silence(0.4);
    let wave = match breaks {
        Break::Crumbles => wave
            .noise(rng, (0.0, 0.03), 1.0, &[Pass::Low(1800.0)])
            .noise(
                rng,
                (0.03, 0.09),
                0.25,
                &[Pass::High(1500.0), Pass::Low(5000.0)],
            ),
        Break::Chips | Break::Yields => wave
            .noise(rng, (0.0, 0.012), 1.2, &[Pass::High(1200.0)])
            .noise(rng, (0.0, 0.04), 0.8, &[Pass::Low(2500.0)])
            .noise(rng, (0.05, 0.07), 0.2, &[Pass::High(3000.0)]),
        Break::Shatters => wave
            .noise(rng, (0.0, 0.02), 1.0, &[Pass::High(3500.0)])
            .tone((0.0, 0.06), 0.3, (3900.0, 3700.0))
            .tone((0.02, 0.09), 0.25, (5300.0, 5200.0))
            .noise(rng, (0.04, 0.11), 0.4, &[Pass::High(5000.0)]),
        Break::Splinters => wave.tone((0.0, 0.03), 1.0, (320.0, 180.0)).noise(
            rng,
            (0.0, 0.025),
            0.9,
            &[Pass::Low(3000.0), Pass::High(300.0)],
        ),
        Break::Dents => wave
            .noise(rng, (0.0, 0.006), 1.0, &[Pass::High(2500.0)])
            .tone((0.0, 0.12), 0.5, (1870.0, 1840.0))
            .tone((0.0, 0.08), 0.35, (3120.0, 3080.0)),
        Break::Scatters => wave
            .noise(rng, (0.0, 0.05), 1.0, &[Pass::Low(1300.0)])
            .noise(
                rng,
                (0.02, 0.08),
                0.3,
                &[Pass::High(900.0), Pass::Low(3500.0)],
            ),
    };
    wave.file(0.7)
}

fn footstep(rng: &mut DetRng, low: f32, high: f32, thud: f32) -> AudioSource {
    Wave::silence(0.2)
        .noise(rng, (0.0, 0.018), 0.8, &[Pass::Low(high), Pass::High(low)])
        .noise(
            rng,
            (0.045, 0.022),
            0.45,
            &[Pass::Low(high * 0.8), Pass::High(low)],
        )
        .tone((0.0, 0.03), thud, (120.0, 70.0))
        .file(0.5)
}

/// The recording with this name, if there is one, or the sound made here.
fn recorded(folder: &Path, name: &str, made: AudioSource) -> AudioSource {
    match std::fs::read(folder.join(name).with_extension("wav")) {
        // Anything else would silence the game when it is played.
        Ok(bytes) if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") => {
            AudioSource {
                bytes: bytes.into(),
            }
        }
        Ok(_) => {
            warn!("{name}.wav is not a WAV file: the sound made here takes its place");
            made
        }
        Err(_) => made,
    }
}

/// The name of the recording of a shot against what breaks this way.
fn impact_name(breaks: Break) -> &'static str {
    match breaks {
        Break::Crumbles => "colpo_intonaco",
        Break::Chips => "colpo_pietra",
        Break::Shatters => "colpo_vetro",
        Break::Splinters => "colpo_legno",
        Break::Dents => "colpo_ferro",
        Break::Scatters => "colpo_terra",
        Break::Yields => "colpo_acqua",
    }
}

fn make(
    mut commands: Commands,
    config: Res<ClientConfig>,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    let folder = config.assets_dir.join("suoni");
    let mut add = |name: &str, made: AudioSource| sources.add(recorded(&folder, name, made));
    let rng = &mut DetRng::new(0x50_4E_44);
    let breaks = [
        Break::Crumbles,
        Break::Chips,
        Break::Shatters,
        Break::Splinters,
        Break::Dents,
        Break::Scatters,
        Break::Yields,
    ];
    let steel = Wave::silence(0.9)
        .noise(rng, (0.0, 0.005), 1.0, &[Pass::High(2000.0)])
        .tone((0.0, 0.3), 0.6, (1240.0, 1230.0))
        .tone((0.0, 0.22), 0.4, (2710.0, 2700.0))
        .tone((0.0, 0.12), 0.3, (4180.0, 4170.0));
    let slide = Wave::silence(0.7).noise(
        rng,
        (0.0, 0.28),
        1.0,
        &[Pass::Low(2200.0), Pass::High(350.0)],
    );
    let bell = Wave::silence(1.4)
        .tone((0.0, 0.5), 0.6, (880.0, 880.0))
        .tone((0.0, 0.35), 0.35, (1760.0, 1760.0))
        .tone((0.0, 0.2), 0.2, (2640.0, 2640.0));
    let sounds = Sounds {
        shots: Gun::ALL
            .iter()
            .map(|gun| {
                let name = match gun {
                    Gun::Corso => "sparo_corso",
                    Gun::Pigna => "sparo_pigna",
                };
                add(name, shot(rng, *gun))
            })
            .collect(),
        empty: add("vuoto", click(rng, 2100.0, 0.6).file(0.5)),
        magazine_out: add("caricatore_fuori", click(rng, 1200.0, 1.0).file(0.6)),
        magazine_in: add("caricatore_dentro", click(rng, 800.0, 1.2).file(0.8)),
        impacts: breaks
            .iter()
            .map(|breaks| (*breaks, add(impact_name(*breaks), impact(rng, *breaks))))
            .collect(),
        steel: add("bersaglio", steel.file(0.8)),
        steps: [
            add("passo_pietra", footstep(rng, 350.0, 3200.0, 0.5)),
            add("passo_terra", footstep(rng, 120.0, 1300.0, 0.4)),
            add("passo_legno", footstep(rng, 160.0, 1800.0, 1.0)),
        ],
        slide: add("scivolata", slide.file(0.6)),
        tick: add(
            "battito",
            Wave::silence(0.12)
                .tone((0.0, 0.03), 1.0, (1500.0, 1500.0))
                .file(0.6),
        ),
        bell: add("campana", bell.file(0.7)),
    };
    commands.insert_resource(sounds);
}

fn play(
    mut commands: Commands,
    sounds: Option<Res<Sounds>>,
    session: Res<Session>,
    mut happened: MessageReader<Happened>,
    mut chance: Local<u64>,
) {
    let Some(sounds) = sounds else { return };
    for Happened(event) in happened.read() {
        *chance += 1;
        // Never twice exactly the same.
        let pace = DetRng::new(*chance).between(0.94, 1.06);
        // In the ears, or somewhere in the city.
        let mut sound = |source: &Handle<AudioSource>, loud: f32, at: Option<Vec3>| {
            let settings = PlaybackSettings {
                mode: PlaybackMode::Despawn,
                volume: Volume::Linear(loud),
                speed: pace,
                spatial: at.is_some(),
                ..default()
            };
            let place = Transform::from_translation(at.unwrap_or_default());
            commands.spawn((AudioPlayer(source.clone()), settings, place));
        };
        match event {
            Event::Shot { end, .. } => {
                if let Some(shot) = sounds.shots.get(session.0.arms().held() as usize) {
                    sound(shot, 0.55, None);
                }
                if let Some(Struck::City(hit)) = end {
                    let breaks = hit.matter.breaks();
                    let found = sounds.impacts.iter().find(|(of, _)| *of == breaks);
                    if let Some((_, source)) = found {
                        // Sounds fade with distance: far walls are helped.
                        sound(source, 2.0 + hit.distance * 0.25, Some(hit.point));
                    }
                }
            }
            Event::Gun(Report::Empty) => sound(&sounds.empty, 0.5, None),
            Event::Gun(Report::ReloadStarted) => sound(&sounds.magazine_out, 0.5, None),
            Event::Gun(Report::Reloaded | Report::Taken(_)) => {
                sound(&sounds.magazine_in, 0.5, None);
            }
            Event::Gun(Report::Fired(_)) => {}
            Event::Body(stirred) => match stirred {
                Stirred::Step(on) => sound(&sounds.steps[footing(*on)], 0.16, None),
                Stirred::Jumped => sound(&sounds.steps[1], 0.12, None),
                Stirred::Landed(on, speed) => {
                    sound(&sounds.steps[footing(*on)], (speed * 0.07).min(0.6), None);
                }
                Stirred::Slid(_) => sound(&sounds.slide, 0.3, None),
            },
            Event::Range(event) => match event {
                RangeEvent::TargetHit { part, down, .. } => {
                    let loud = if *part == Part::Head || *down {
                        0.5
                    } else {
                        0.28
                    };
                    sound(&sounds.steel, loud, None);
                }
                RangeEvent::CountdownStarted => sound(&sounds.tick, 0.4, None),
                RangeEvent::Started | RangeEvent::Ended(_) => sound(&sounds.bell, 0.5, None),
            },
        }
    }
}

/// Which footstep a matter gives: hard, soft or hollow.
fn footing(on: Matter) -> usize {
    match on {
        Matter::Earth | Matter::Gravel | Matter::Foliage | Matter::Water => 1,
        Matter::Wood | Matter::Iron | Matter::Bronze => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_is_a_whole_wav_file_that_ends_in_silence() {
        let file = shot(&mut DetRng::new(1), Gun::Corso);
        let bytes: &[u8] = &file.bytes;
        assert_eq!((&bytes[..4], &bytes[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
        assert_eq!(bytes.len(), 44 + (1.1 * RATE as f32) as usize * 2);
        let samples: Vec<i16> = bytes[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| i16::from_le_bytes(*two))
            .collect();
        let loudest = samples
            .iter()
            .map(|sample| sample.unsigned_abs())
            .max()
            .unwrap_or(0);
        assert!(loudest > 30_000 && samples.last().is_some_and(|last| last.abs() < 60));
    }

    #[test]
    fn a_recording_takes_the_place_of_what_is_made_here() {
        let folder = std::env::temp_dir().join("3dgame-suoni-prova");
        std::fs::create_dir_all(&folder).expect("a folder");
        let made = || Wave::silence(0.1).file(1.0);
        let real = Wave::silence(0.2).file(1.0);
        std::fs::write(folder.join("vero.wav"), &real.bytes).expect("written");
        std::fs::write(folder.join("rotto.wav"), b"not a sound").expect("written");
        assert_eq!(recorded(&folder, "vero", made()).bytes, real.bytes);
        assert_eq!(recorded(&folder, "rotto", made()).bytes, made().bytes);
        assert_eq!(recorded(&folder, "manca", made()).bytes, made().bytes);
    }

    #[test]
    fn low_and_high_filters_do_what_they_say() {
        // How often neighbours differ in sign: more for higher sounds.
        let crossings = |filter| {
            let wave = Wave::silence(0.3).noise(&mut DetRng::new(5), (0.0, 9.0), 1.0, &[filter]);
            wave.0
                .windows(2)
                .filter(|pair| pair[0] * pair[1] < 0.0)
                .count()
        };
        assert!(crossings(Pass::Low(300.0)) * 3 < crossings(Pass::High(5000.0)));
    }
}
