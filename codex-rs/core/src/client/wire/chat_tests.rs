use super::*;
use codex_protocol::models::ContentItem;
use codex_protocol::models::FunctionCallOutputBody;
use codex_protocol::models::FunctionCallOutputPayload;

fn text_message(role: &str, text: &str) -> ResponseItem {
    ResponseItem::Message {
        encrypted_content: None,
        status: None,
        id: None,
        role: role.to_string(),
        content: vec![ContentItem::InputText {
            text: text.to_string(),
        }],
        phase: None,
        internal_chat_message_metadata_passthrough: None,
    }
}

fn function_call(call_id: &str, name: &str) -> ResponseItem {
    ResponseItem::FunctionCall {
        encrypted_content: None,
        status: None,
        id: None,
        name: name.to_string(),
        namespace: None,
        arguments: "{}".to_string(),
        encrypted_function_args: None,
        call_id: call_id.to_string(),
        internal_chat_message_metadata_passthrough: None,
    }
}

fn tool_output(call_id: &str, text: &str) -> ResponseItem {
    ResponseItem::FunctionCallOutput {
        id: None,
        call_id: Some(call_id.to_string()),
        name: None,
        namespace: None,
        output: FunctionCallOutputPayload {
            body: FunctionCallOutputBody::Text(text.to_string()),
            success: Some(true),
        },
        internal_chat_message_metadata_passthrough: None,
    }
}

#[test]
fn developer_messages_are_mapped_to_system_role() {
    assert_eq!(map_chat_role("developer"), "system");
    assert_eq!(map_chat_role("user"), "user");
}

#[test]
fn parallel_tool_calls_are_coalesced_and_results_remain_adjacent() {
    let messages = build_chat_messages(
        "instructions",
        vec![
            text_message("user", "run both"),
            function_call("call-1", "first"),
            function_call("call-2", "second"),
            tool_output("call-1", "one"),
            tool_output("call-2", "two"),
        ],
        &ChatTools::default(),
    );

    assert_eq!(messages[0]["role"], "system");
    assert_eq!(messages[1]["role"], "user");
    assert_eq!(messages[2]["role"], "assistant");
    assert_eq!(messages[2]["tool_calls"].as_array().unwrap().len(), 2);
    assert_eq!(messages[3]["role"], "tool");
    assert_eq!(messages[3]["tool_call_id"], "call-1");
    assert_eq!(messages[4]["role"], "tool");
    assert_eq!(messages[4]["tool_call_id"], "call-2");
}

#[test]
fn orphaned_tool_calls_are_not_replayed() {
    let messages = build_chat_messages(
        "",
        vec![function_call("call-orphan", "first")],
        &ChatTools::default(),
    );
    assert!(messages.is_empty());
}

#[test]
fn chat_namespaces_round_trip_through_schema_and_history() {
    use codex_tools::JsonSchema;
    use codex_tools::ResponsesApiNamespace;
    use codex_tools::ResponsesApiNamespaceTool;
    use codex_tools::ResponsesApiTool;
    use codex_tools::ToolSpec;

    let pairs = [
        ("mcp__hmr", "knowledge_search"),
        ("mcp__winshun", "get_settings"),
        ("mcp__other", "knowledge_search"),
        ("mcp__one__two", "lookup"),
        ("mcp__one", "two__lookup"),
    ];
    let specs = pairs.map(|(ns, name)| {
        ToolSpec::Namespace(ResponsesApiNamespace {
            name: ns.to_string(),
            description: String::new(),
            tools: vec![ResponsesApiNamespaceTool::Function(ResponsesApiTool {
                name: name.to_string(),
                description: String::new(),
                strict: false,
                defer_loading: None,
                parameters: JsonSchema::object(std::collections::BTreeMap::new(), None, None),
                output_schema: None,
            })],
        })
    });
    let tools = create_tools_json_for_chat_completions(&specs);
    assert_eq!(tools.routes.len(), pairs.len());
    for ((ns, name), definition) in pairs.into_iter().zip(&tools.definitions) {
        let wire = definition["function"]["name"].as_str().unwrap();
        let expected = (Some(ns.to_string()), name.to_string());
        assert_eq!(tools.routes.get(wire), Some(&expected));
        let mut call = function_call("call", name);
        if let ResponseItem::FunctionCall { namespace, .. } = &mut call {
            *namespace = Some(ns.to_string());
        }
        let messages = build_chat_messages("", vec![call, tool_output("call", "ok")], &tools);
        assert_eq!(messages[0]["tool_calls"][0]["function"]["name"], wire);
        assert_eq!(messages[1]["tool_call_id"], "call");
    }
    assert_eq!(
        tools.definitions[0]["function"]["name"],
        "mcp__hmr__knowledge_search"
    );
    assert_eq!(
        tools.definitions[1]["function"]["name"],
        "mcp__winshun__get_settings"
    );
}
