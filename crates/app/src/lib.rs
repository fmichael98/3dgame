//! # game-app
//!
//! The game in progress ([`session`]) and the doors through which the
//! outside comes in ([`ports`]). What is drawn of the city passes through
//! here as plain numbers ([`scenery`]): neither the format of the map nor
//! the engine is known. What the player chose is in [`settings`].

pub mod ports;
pub mod scenery;
pub mod session;
pub mod settings;

pub use game_domain as domain;
