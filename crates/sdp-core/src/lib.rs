//! Domain types, stage machine, gates and the studio-repo file store.
//! No process spawning, no async runtime, no UI.

pub mod machine;
pub mod project;
pub mod review;
pub mod stage;

pub use machine::*;
pub use project::*;
pub use review::*;
pub use stage::*;
