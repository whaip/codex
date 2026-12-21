//! Portable reasoning-effort mapping for Chat Completions providers.

use codex_protocol::openai_models::ReasoningEffort;

pub(crate) fn chat_reasoning_effort(effort: &ReasoningEffort) -> Option<&'static str> {
    match effort {
        ReasoningEffort::Low | ReasoningEffort::Minimal => Some("low"),
        ReasoningEffort::Medium => Some("medium"),
        ReasoningEffort::High
        | ReasoningEffort::XHigh
        | ReasoningEffort::Max
        | ReasoningEffort::Ultra => Some("high"),
        ReasoningEffort::None | ReasoningEffort::Persistent | ReasoningEffort::Custom(_) => None,
    }
}
