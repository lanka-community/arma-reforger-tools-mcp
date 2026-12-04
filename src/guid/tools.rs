use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::{Tool, ToolAnnotations};

use super::{Error, Result};
use crate::mcp::answer;
use crate::server::no_inputs;

pub fn tools<S: Send + Sync + 'static>() -> ToolRouter<S> {
    let guid_generate = Tool::new(
        "guid_generate",
        "Make a new GUID for the .gproj file of a new mod project. The answer is one GUID only: \
         16 hex characters in upper case, for example 0123456789ABCDEF. The GUID is the ID of \
         the mod: other mods name it in their dependencies, and the Workshop uses it as the \
         mod's ID, so each mod needs its own GUID. Each call gives a different GUID, made from \
         random bytes of the operating system. When the operating system gives no random bytes, \
         the answer is an error that says to call again.",
        no_inputs(),
    )
    .with_title("Make a mod GUID")
    .annotate(labels());
    ToolRouter::new().with_route((guid_generate, || async { answer(generate()) }))
}

fn generate() -> Result<String> {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).map_err(Error::NoRandomBytes)?;
    Ok(format!("{:016X}", u64::from_be_bytes(bytes)))
}

fn labels() -> ToolAnnotations {
    ToolAnnotations::new()
        .read_only(true)
        .destructive(false)
        .idempotent(false)
        .open_world(false)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::mcp::test_support;

    #[tokio::test]
    async fn returns_16_hex_characters_in_upper_case() {
        let client = test_support::connect(tools()).await;

        let answer = test_support::call(&client, "guid_generate", json!({})).await;

        assert!(!answer.is_error, "{}", answer.text);
        assert_eq!(answer.text.len(), 16, "{}", answer.text);
        assert!(
            answer
                .text
                .chars()
                .all(|c| matches!(c, '0'..='9' | 'A'..='F')),
            "{}",
            answer.text
        );
    }

    #[tokio::test]
    async fn returns_a_different_guid_on_each_call() {
        let client = test_support::connect(tools()).await;

        let first = test_support::call(&client, "guid_generate", json!({})).await;
        let second = test_support::call(&client, "guid_generate", json!({})).await;

        assert!(!first.is_error, "{}", first.text);
        assert!(!second.is_error, "{}", second.text);
        assert_ne!(first.text, second.text);
    }
}
