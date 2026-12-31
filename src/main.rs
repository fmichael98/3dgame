//! The game executable: the composition root.
//!
//! The only place that knows every part of the hexagon: it says where the
//! map is and starts the client on top.

// No console window next to the game on Windows (debug builds keep it).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use game_client::config::{Hour, Script};
use game_client::{Capture, ClientConfig, Quality, Viewpoint, WindowChoice};
use game_map::Package;

/// The folder of the package of the map, beside the program.
const MAP_FOLDER: &str = "rimini-mappa";

/// 3dgame: si gioca dentro il centro storico di Rimini.
#[derive(Debug, Parser)]
#[command(
    about = "3dgame — si gioca dentro il centro storico di Rimini",
    version
)]
struct Cli {
    /// La cartella del pacchetto della mappa (se non è accanto al programma).
    #[arg(long, value_name = "CARTELLA")]
    map: Option<PathBuf>,
    /// Il luogo del poligono, come si chiama nella mappa.
    #[arg(long, default_value = "Piazza Cavour")]
    place: String,
    /// Il seme: lo stesso seme dà gli stessi bersagli.
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Finestra invece che schermo intero.
    #[arg(long)]
    windowed: bool,
    /// Dimensioni della finestra, per esempio 1920x1080.
    #[arg(long, value_parser = parse_size)]
    size: Option<(u32, u32)>,
    /// Aspetta lo schermo prima di mostrare un fotogramma.
    #[arg(long)]
    vsync: bool,
    /// Qualità grafica.
    #[arg(long, value_enum, default_value_t = QualityArg::High)]
    quality: QualityArg,
    /// L'ora: di notte o di giorno.
    #[arg(long, value_enum, default_value_t = HourArg::Notte)]
    hour: HourArg,
    /// Fa saltare alla scheda ciò che sta dietro una casa (in prova: con
    /// Bevy 0.20 ciò che si muove a tratti sparisce).
    #[arg(long)]
    skip_hidden: bool,
    /// Cartella con i caratteri (se non è accanto al programma).
    #[arg(long)]
    assets: Option<PathBuf>,
    /// Dove stare all'inizio: metri a est, a nord, direzione (0 = nord,
    /// 90 = est), sguardo in su, in gradi.
    #[arg(long, value_name = "EST,NORD,DIREZIONE,SU", value_parser = parse_view, allow_hyphen_values = true)]
    start: Option<Viewpoint>,
    /// Salva delle schermate in questa cartella ed esce.
    #[arg(long, value_name = "CARTELLA")]
    capture: Option<PathBuf>,
    /// Momenti delle schermate, in secondi da quando appare la città.
    #[arg(long, value_delimiter = ',', default_value = "1")]
    capture_at: Vec<f32>,
    /// Fotogrammi disegnati per ogni secondo di gioco durante le schermate.
    #[arg(long, value_name = "FPS", default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=60))]
    capture_fps: u32,
    /// Che cosa fanno le mani intanto.
    #[arg(long, value_enum, default_value_t = ScriptArg::Look)]
    script: ScriptArg,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum QualityArg {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum HourArg {
    Notte,
    Giorno,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ScriptArg {
    Look,
    Fire,
    Aim,
    Burst,
    Pistol,
    Reload,
    Run,
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let (width, height) = text
        .split_once('x')
        .ok_or("larghezza x altezza, per esempio 1280x720")?;
    let parse = |part: &str| {
        part.parse::<u32>()
            .map_err(|error| format!("`{part}`: {error}"))
    };
    Ok((parse(width)?, parse(height)?))
}

fn parse_view(text: &str) -> Result<Viewpoint, String> {
    let numbers = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f32>()
                .map_err(|error| format!("`{part}`: {error}"))
        })
        .collect::<Result<Vec<f32>, String>>()?;
    match numbers.as_slice() {
        [east, north, rest @ ..]
            if rest.len() <= 2 && numbers.iter().all(|number| number.is_finite()) =>
        {
            Ok(Viewpoint {
                east: *east,
                north: *north,
                bearing: rest.first().copied().unwrap_or(0.0),
                pitch: rest.get(1).copied().unwrap_or(0.0),
            })
        }
        _ => Err("EST,NORD e poi, se serve, DIREZIONE,SU: per esempio -110,-5,250".to_owned()),
    }
}

/// A folder given by hand, or beside the program, or in the repository when
/// run from it with `cargo run`.
fn folder(given: Option<PathBuf>, name: &str) -> PathBuf {
    if let Some(given) = given {
        // Bevy resolves relative paths against the program: make it whole.
        return std::path::absolute(&given).unwrap_or(given);
    }
    let beside = std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(|folder| folder.join(name)));
    let here = std::env::var_os("CARGO_MANIFEST_DIR").map(|root| PathBuf::from(root).join(name));
    beside
        .into_iter()
        .chain(here)
        .find(|folder| folder.is_dir())
        .unwrap_or_else(|| std::path::absolute(name).unwrap_or_else(|_| PathBuf::from(name)))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let package = Package(folder(cli.map, MAP_FOLDER));
    let window = match (cli.size, cli.windowed || cli.capture.is_some()) {
        (Some((width, height)), _) => WindowChoice::Windowed { width, height },
        (None, true) => WindowChoice::Windowed {
            width: 1280,
            height: 720,
        },
        (None, false) => WindowChoice::Fullscreen,
    };
    let config = ClientConfig {
        assets_dir: folder(cli.assets, "assets"),
        window,
        vsync: cli.vsync,
        quality: match cli.quality {
            QualityArg::Low => Quality::Low,
            QualityArg::Medium => Quality::Medium,
            QualityArg::High => Quality::High,
        },
        hour: match cli.hour {
            HourArg::Notte => Hour::Night,
            HourArg::Giorno => Hour::Day,
        },
        skip_hidden: cli.skip_hidden,
        place: cli.place,
        seed: cli.seed,
        viewpoint: cli.start,
        capture: cli.capture.map(|folder| Capture {
            folder,
            at_seconds: cli.capture_at,
            frames_per_second: cli.capture_fps,
            script: match cli.script {
                ScriptArg::Look => Script::Look,
                ScriptArg::Fire => Script::Fire,
                ScriptArg::Aim => Script::Aim,
                ScriptArg::Burst => Script::Burst,
                ScriptArg::Pistol => Script::Pistol,
                ScriptArg::Reload => Script::Reload,
                ScriptArg::Run => Script::Run,
            },
        }),
    };
    if game_client::run(Box::new(package), config).is_success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
