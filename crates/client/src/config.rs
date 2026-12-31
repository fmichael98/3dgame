//! How the client was asked to run.

use std::path::PathBuf;

use bevy::prelude::Resource;

/// Rendering quality: a few presets instead of a dozen switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// For weak or software GPUs: a plain sky, no shadows.
    Low,
    /// A real sky, shadows.
    Medium,
    /// Everything: longer and sharper shadows, ambient occlusion, contact
    /// shadows, temporal anti-aliasing.
    #[default]
    High,
}

/// The hour the game is played at.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hour {
    /// Moon, lamps, lit windows.
    #[default]
    Night,
    /// A summer morning.
    Day,
}

/// Where the game is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowChoice {
    /// Borderless full screen on the current monitor.
    Fullscreen,
    /// A window of the given size in logical pixels.
    Windowed {
        /// Width.
        width: u32,
        /// Height.
        height: u32,
    },
}

/// Where to stand and where to look, for pictures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewpoint {
    /// Metres east of the origin of the map.
    pub east: f32,
    /// Metres north of it.
    pub north: f32,
    /// Compass bearing faced, in degrees.
    pub bearing: f32,
    /// Degrees looking up (+) or down (−).
    pub pitch: f32,
}

/// Pictures taken without a person: the game draws a fixed number of frames
/// per second of game time, however slow the machine, plays a small script,
/// saves a picture at each requested moment and quits.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    /// Folder the pictures are written to (created if missing).
    pub folder: PathBuf,
    /// Moments to capture, in seconds since the city appeared, ascending.
    pub at_seconds: Vec<f32>,
    /// Frames drawn per second of game time.
    pub frames_per_second: u32,
    /// What the hands do meanwhile.
    pub script: Script,
}

/// What somebody does while pictures are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Script {
    /// Stands still.
    #[default]
    Look,
    /// Fires from the hip.
    Fire,
    /// Aims and fires.
    Aim,
    /// Fires a dozen rounds and waits: the marks are left to look at.
    Burst,
    /// Takes the pistol and aims.
    Pistol,
    /// Fires once and changes the magazine.
    Reload,
    /// Starts a run at the range and looks at it.
    Run,
}

/// Everything the composition root decides for the client.
#[derive(Debug, Clone, PartialEq, Resource)]
pub struct ClientConfig {
    /// Folder with `fonts/`.
    pub assets_dir: PathBuf,
    /// Window or full screen.
    pub window: WindowChoice,
    /// Wait for the screen before showing a frame.
    pub vsync: bool,
    /// Rendering quality.
    pub quality: Quality,
    /// The hour of the day.
    pub hour: Hour,
    /// Let the card skip what is behind a house.
    pub skip_hidden: bool,
    /// The named place where the range is laid.
    pub place: String,
    /// The seed of the game.
    pub seed: u64,
    /// Where to stand at the start; default: where the range is shot from.
    pub viewpoint: Option<Viewpoint>,
    /// Automated pictures.
    pub capture: Option<Capture>,
}
