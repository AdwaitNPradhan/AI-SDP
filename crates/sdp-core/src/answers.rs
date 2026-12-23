//! Answers to the critic's questions. Filled in by the answers and question-research tasks.

use serde::{Deserialize, Serialize};

/// A suggested answer that question research found on the web.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WebAnswer {}
