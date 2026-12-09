use serde::{Deserialize, Serialize};

pub const TOOLS_APP: u32 = 1_874_910;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportFacts {
    pub tools_buildid: u64,
}
