//! Per-wire request construction and streaming adapters.
//!
//! Protocol-specific code is isolated from the shared Codex client orchestration.

pub(crate) mod chat;
pub(crate) mod reasoning_effort;

use codex_protocol::models::ContentItem;

pub(crate) fn content_items_to_text(content: &[ContentItem]) -> Option<String> {
    let mut parts = Vec::new();
    for item in content {
        match item {
            ContentItem::InputText { text } | ContentItem::OutputText { text, .. }
                if !text.trim().is_empty() =>
            {
                parts.push(text.clone());
            }
            _ => {}
        }
    }

    (!parts.is_empty()).then(|| parts.join("\\n"))
}
