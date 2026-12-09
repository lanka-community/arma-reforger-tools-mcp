use std::fmt;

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

pub struct OutdatedDocs {
    saved: u64,
    installed: u64,
}

impl ImportFacts {
    pub fn outdated_docs(&self, installed: u64) -> Option<OutdatedDocs> {
        (installed != self.tools_buildid).then_some(OutdatedDocs {
            saved: self.tools_buildid,
            installed,
        })
    }
}

impl fmt::Display for OutdatedDocs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "The API docs are from Arma Reforger Tools build {}, but build {} is installed.",
            self.saved, self.installed
        )
    }
}
