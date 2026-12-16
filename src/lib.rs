#![forbid(unsafe_code)]
//! SkyLyn — logical L0–L4 responsibilities, not five mandatory crates.
//! Engine-independent ownership and gateway live in `core`; RA2 semantics
//! and Actor policies live in `ra2`. Only the host adapter may write to the game.
pub mod core;
pub mod ra2;
