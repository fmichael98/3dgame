//! What the game needs from outside.

use game_domain::world::World;
use thiserror::Error;

use crate::scenery::Scenery;

/// What a source is busy with, for who waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Reading the files.
    Reading,
    /// Decoding the pictures.
    Pictures,
    /// Sorting the triangles for the shots.
    Sorting,
}

/// Why a city could not be had: words for the player.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct SourceError(pub String);

/// Where a map comes from: to be written on the page of the credits.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Origin {
    /// The commit of the repository of the map.
    pub commit: String,
    /// When the package was made.
    pub date: String,
    /// Sources and licences, as the package tells them.
    pub credits: String,
}

/// A city ready to be played in and drawn.
#[derive(Debug)]
pub struct City {
    /// For the rules.
    pub world: World,
    /// For the eyes.
    pub scenery: Scenery,
    /// Where it comes from.
    pub origin: Origin,
}

/// Gives a city.
pub trait CitySource: Send {
    /// Reads it. Slow: `say` is told what is being done.
    fn load(&self, say: &mut dyn FnMut(Stage)) -> Result<City, SourceError>;
}

/// Keeps a few lines of text between a game and the next.
pub trait Drawer: Send + Sync {
    /// What was kept, if anything.
    fn read(&self) -> Option<String>;
    /// Keeps this instead.
    fn write(&self, text: &str) -> Result<(), SourceError>;
}
