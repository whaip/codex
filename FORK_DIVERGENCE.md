# Fork divergence: native Chat Completions wire

## Baseline

- Upstream repository: `openai/codex`
- Upstream baseline at implementation start: `f3db17136230eb1613c06906ee78aa6c13619c9f`
- Fork repository: `whaip/codex`
- Development branch: `feature/chat-completions`
- Feature PR: https://github.com/whaip/codex/pull/1

The upstream `main` branch remains the clean synchronization point. Do not develop this feature directly on `main`.

## Design boundary

The default `responses` wire remains unchanged. The Chat Completions implementation is selected only when a provider explicitly sets:

```toml
model_provider = "my-provider"

[model_providers.my-provider]
name = "My Chat Provider"
base_url = "https://api.example.com/v1"
env_key = "MY_API_KEY"
wire_api = "chat"
```

The Chat-specific request and streaming implementation is isolated under
`codex-rs/core/src/client/wire/chat.rs`. The HTTP endpoint and SSE decoder live
under `codex-rs/codex-api/src/endpoint/chat_completions.rs` and
`codex-rs/codex-api/src/sse/chat_completions.rs`.

## Fork-only files

- `codex-rs/core/src/client/wire/chat.rs`
- `codex-rs/core/src/client/wire/mod.rs`
- `codex-rs/core/src/client/wire/reasoning_effort.rs`
- `codex-rs/core/src/client/wire/chat_tests.rs`
- `codex-rs/codex-api/src/endpoint/chat_completions.rs`
- `codex-rs/codex-api/src/sse/chat_completions.rs`
- `codex-rs/codex-api/src/sse/chat_completions_tests.rs`

## Upstream files with narrow changes

- `codex-rs/core/src/client.rs`: module registration, endpoint constant, and one dispatch arm.
- `codex-rs/model-provider-info/src/lib.rs`: `WireApi::Chat` serialization and parsing.
- `codex-rs/tools/src/tool_spec.rs` and `codex-rs/tools/src/lib.rs`: Chat function-tool schema conversion.
- `codex-rs/codex-api/src/lib.rs`, `endpoint/mod.rs`, `sse/mod.rs`: endpoint and stream registration.
- `codex-rs/config/src/thread_config/proto/codex.thread_config.v1.proto` and generated `.rs`: remote config enum.
- `codex-rs/config/src/thread_config/remote.rs`: remote config mapping.
- `codex-rs/core/config.schema.json`: accepted config value.
- `codex-rs/model-provider-info/src/model_provider_info_tests.rs`: config parsing regression test.

## Synchronization rules

When rebasing onto a newer upstream commit:

1. Keep upstream `main` untouched; update it from `openai/codex` first.
2. Rebase or replay the fork-only wire modules as a separate patch.
3. Re-check the internal contracts used by the adapter:
   `ResponseItem`, `ResponseEvent`, `ResponseStream`, `OpenedModelResponse`,
   `ModelClientSession`, `ToolSpec`, `TokenUsage`, and remote config protobufs.
4. Re-run formatting, provider-config tests, Chat SSE tests, and core agent/tool-loop tests.
5. Verify that `wire_api = "responses"` still follows the unmodified upstream path.
6. Record the new upstream baseline SHA in this file after successful validation.

Avoid broad cherry-picks from third-party forks. Their additional protocol, auth,
and agent changes are not part of this feature.

## Current compatibility boundaries

- Chat Completions is stateless from Codex's perspective: the adapter sends the
  reconstructed message history on each request; it does not use
  `previous_response_id`.
- Function tools are converted to Chat Completions tool definitions. Responses-only
  tools such as hosted web search and tool search are omitted.
- Freeform tools are omitted because Chat Completions has no equivalent payload
  contract.
- The initial message converter preserves text and reasoning text. Image/audio
  content conversion still requires explicit implementation and tests; do not
  assume multimodal parity with Responses.
- Chat streaming currently uses stream closure for cancellation. It does not
  provide Responses WebSocket behavior or server-side continuation state.

## Validation status

The implementation has been committed to `feature/chat-completions` and opened
as a draft PR. The GitHub integration used for this change did not expose a
Rust build/test runner, and no CI checks were reported for the PR at the time
this file was written. Do not merge or publish binaries until CI or a local
Rust toolchain confirms compilation, formatting, and regression tests.

## HMR recall

The Windows add-on in integrations/hmr uses the public UserPromptSubmit command hook and additionalContext. No core patches. Preserve the user hook directory across updates. Re-run the preview tests and verify hook trust and injection after upstream changes. Push a preview/hmr-* branch at the tested SHA to build and publish.

## Preview upstream synchronization (2026-12-26)

- Preview source merges upstream `2c3aa99b28a441c46d5ccff3deb0e794d7cef93b` with fork `963023e380043b326dfeece89c69bd042e05e71c` (177 upstream commits, 32 fork commits).
- Local merge: no conflicts; HMR Python tests: 6 passed; merged configuration schema differs from upstream only by the Chat wire enum. Rust compilation and Windows runtime validation are separate release gates.
- Retain the Windows preview profile and use a same-toolchain cache fallback when upstream changes Cargo.lock. Cargo validates dependency fingerprints; cache hits are not guaranteed.
- Upstream MCP exposure/deferral changes require follow-up live Chat tool-routing verification; the existing Chat adapter omits Responses-only Tool Search.
