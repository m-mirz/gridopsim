//! The whole game without a screen.
//!
//! A [`Game`] is a [`World`](world::World) that only [`Game::apply`] and [`Game::tick`] change. The
//! same seed and the same commands at the same times give the same game, so nothing here reads a
//! clock or keeps its state in an order that varies.

pub mod command;
pub mod data;
pub mod demand;
pub mod game;
pub mod island;
pub mod physics;
pub mod protection;
pub mod rng;
pub mod snapshot;
pub mod time;
pub mod world;

pub use command::{Command, Quote, Refusal};
pub use data::Data;
pub use game::Game;
pub use snapshot::Snapshot;
