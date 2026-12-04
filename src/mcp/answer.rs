use std::fmt::Display;

use rmcp::model::{CallToolResult, ContentBlock};

// ast-grep-ignore: string-error
pub type Answer = Result<String, String>;

pub fn answer<T: Into<String>, E: Display>(result: Result<T, E>) -> CallToolResult {
    match result {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
    }
}
