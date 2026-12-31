//! # game-domain
//!
//! The rules of the game, and nothing else: no engine, no files, no clock,
//! no hidden randomness. The same map, seed and inputs give the same match
//! on every machine, bit for bit; that is what a server and its players
//! will need to agree on.
//!
//! * [`world`] — the city as the rules see it: where one stands
//!   ([`walkable`]), what stops a shot ([`solid`]), the named places;
//! * [`body`] — somebody who walks, runs, jumps, crouches and slides;
//! * [`weapon`] — guns: rate of fire, spread, recoil, reloading;
//! * [`target`] and [`range`] — the first game mode, a shooting range;
//! * [`matter`] — what things are made of, for whatever hits them;
//! * [`math`], [`rng`], [`units`], [`grid`] — the tools of the above.

pub mod body;
pub mod grid;
pub mod math;
pub mod matter;
pub mod range;
pub mod rng;
pub mod solid;
pub mod target;
pub mod units;
pub mod walkable;
pub mod weapon;
pub mod world;

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
