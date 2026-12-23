//! Model levels and the usage limit. Filled in by the levels task.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LimitStatus {}
