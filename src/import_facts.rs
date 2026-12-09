use serde::{Deserialize, Serialize};

pub const TOOLS_APP: u32 = 1_874_910;

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ImportFacts {
    pub tools_buildid: u64,
    pub wiki_pages: usize,
    pub engine_pages: usize,
    pub enfusion_classes: usize,
    pub arma_classes: usize,
}
