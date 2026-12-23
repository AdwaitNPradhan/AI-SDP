//! Domain types, stage machine, gates and the studio-repo file store.
//! No process spawning, no async runtime, no UI.

pub mod project;
pub mod stage;

pub use project::*;
pub use stage::*;
