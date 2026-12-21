use crate::FreeformTool;
use crate::JsonSchema;
use crate::LoadableToolSpec;
use crate::ResponsesApiNamespace;
use crate::ResponsesApiNamespaceTool;
use crate::ResponsesApiTool;
use crate::default_namespace_description;
use codex_protocol::DEFAULT_FUNCTION_NAMESPACE;
use codex_protocol::config_types::WebSearchContextSize;
use codex_protocol::config_types::WebSearchFilters as ConfigWebSearchFilters;
use codex_protocol::config_types::WebSearchUserLocation as ConfigWebSearchUserLocation;
use codex_protocol::config_types::WebSearchUserLocationType;
use serde::Serialize;
use serde_json::Value;
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::sync::Arc;
use tracing::debug;
use tracing::warn;

/// When serialized as JSON, this produces a valid "Tool" in the OpenAI
/// Responses API.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type")]
pub enum ToolSpec {
    #[serde(rename = "function")]
    Function(ResponsesApiTool),
    #[serde(rename = "namespace")]
    Namespace(ResponsesApiNamespace),
    #[serde(rename = "tool_search")]
    ToolSearch {
        execution: String,
        description: String,
        parameters: JsonSchema,
    },
    // TODO: Understand why we get an error on web_search although the API docs
    // say it's supported.
    // https://platform.openai.com/docs/guides/tools-web-search?api-mode=responses#:~:text=%7B%20type%3A%20%22web_search%22%20%7D%2C
    // `external_web_access` distinguishes cached from live-capable search, while
    // `indexed_web_access` restricts live fetches to indexed URLs.
    // https://platform.openai.com/docs/guides/tools-web-search#live-internet-access
    #[serde(rename = "web_search")]
    WebSearch {
        #[serde(skip_serializing_if = "Option::is_none")]
        external_web_access: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        indexed_web_access: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        filters: Option<ResponsesApiWebSearchFilters>,
        #[serde(skip_serializing_if = "Option::is_none")]
        user_location: Option<ResponsesApiWebSearchUserLocation>,
        #[serde(skip_serializing_if = "Option::is_none")]
        search_context_size: Option<WebSearchContextSize>,
        #[serde(skip_serializing_if = "Option::is_none")]
        search_content_types: Option<Vec<String>>,
    },
    #[serde(rename = "custom")]
    Freeform(FreeformTool),
}

impl ToolSpec {
    pub fn name(&self) -> &str {
        match self {
            ToolSpec::Function(tool) => tool.name.as_str(),
            ToolSpec::Namespace(namespace) => namespace.name.as_str(),
            ToolSpec::ToolSearch { .. } => "tool_search",
            ToolSpec::WebSearch { .. } => "web_search",
            ToolSpec::Freeform(tool) => tool.name.as_str(),
        }
    }
}

impl From<LoadableToolSpec> for ToolSpec {
    fn from(value: LoadableToolSpec) -> Self {
        match value {
            LoadableToolSpec::Function(tool) => ToolSpec::Function(tool),
            LoadableToolSpec::Namespace(namespace) => ToolSpec::Namespace(namespace),
        }
    }
}

/// Returns JSON values that are compatible with Function Calling in the
/// Responses API:
/// https://platform.openai.com/docs/guides/function-calling?api-mode=responses
pub fn create_tools_json_for_responses_api(
    tools: &[ToolSpec],
) -> Result<Vec<Value>, serde_json::Error> {
    let mut tools_json = Vec::new();

    for tool in tools {
        let json = serde_json::to_value(tool)?;
        tools_json.push(json);
    }

    Ok(tools_json)
}

pub fn create_tools_json_for_responses_lite<'a>(
    tools: impl IntoIterator<Item = &'a ToolSpec>,
) -> Result<Vec<Value>, serde_json::Error> {
    let mut members = Vec::new();
    let mut description = None;
    let mut functions_index = None;
    let mut tools_json = Vec::new();

    for tool in tools {
        match tool {
            ToolSpec::Function(_) | ToolSpec::Freeform(_) => {
                members.push(serde_json::to_value(tool)?);
            }
            ToolSpec::Namespace(namespace) if namespace.name == DEFAULT_FUNCTION_NAMESPACE => {
                if !namespace.description.trim().is_empty() {
                    description = Some(&namespace.description);
                }
                for member in &namespace.tools {
                    members.push(serde_json::to_value(member)?);
                }
            }
            tool => {
                tools_json.push(serde_json::to_value(tool)?);
                continue;
            }
        }
        functions_index.get_or_insert(tools_json.len());
    }

    if let Some(functions_index) = functions_index
        && !members.is_empty()
    {
        // The serialized bytes feed the additional_tools ID. Keep the namespace field order.
        let mut namespace = serde_json::to_value(ToolSpec::Namespace(ResponsesApiNamespace {
            name: DEFAULT_FUNCTION_NAMESPACE.to_string(),
            description: description
                .cloned()
                .unwrap_or_else(|| default_namespace_description(DEFAULT_FUNCTION_NAMESPACE)),
            tools: Vec::new(),
        }))?;
        namespace["tools"] = Value::Array(members);
        tools_json.insert(functions_index, namespace);
    }

    Ok(tools_json)
}

/// Only definitions go on the wire. Routes belong to this request, including
/// when several providers or turns run concurrently.
#[derive(Default)]
pub struct ChatTools {
    pub definitions: Vec<Value>,
    pub routes: BTreeMap<String, (Option<String>, String)>,
}

impl ChatTools {
    fn register(&mut self, namespace: Option<&str>, name: &str) -> String {
        let namespace = namespace.filter(|ns| *ns != DEFAULT_FUNCTION_NAMESPACE);
        let identity = (namespace.map(str::to_owned), name.to_owned());
        let mut wire = self.wire_name(namespace, name);
        // Even two distinct pairs can flatten to the same string when
        // components contain "__". Never overwrite an earlier route.
        let mut suffix = self.routes.len();
        while self
            .routes
            .get(&wire)
            .is_some_and(|prior| prior != &identity)
        {
            wire = format!("codex_chat_tool_{suffix}");
            suffix += 1;
        }
        self.routes.insert(wire.clone(), identity);
        wire
    }

    pub fn wire_name(&self, namespace: Option<&str>, name: &str) -> String {
        let namespace = namespace.filter(|ns| *ns != DEFAULT_FUNCTION_NAMESPACE);
        let flat = match namespace {
            Some(ns) => format!("{ns}__{name}"),
            None => name.to_owned(),
        };
        if self
            .routes
            .get(&flat)
            .is_some_and(|(ns, local)| ns.as_deref() != namespace || local != name)
            && let Some((wire, _)) = self
                .routes
                .iter()
                .find(|(_, (ns, local))| ns.as_deref() == namespace && local == name)
        {
            return wire.clone();
        }
        flat
    }
}

pub fn create_tools_json_for_chat_completions(tools: &[ToolSpec]) -> ChatTools {
    let mut output = ChatTools::default();
    for tool in tools {
        match tool {
            ToolSpec::Function(function) => {
                let wire = output.register(None, &function.name);
                output.definitions.push(chat_function_tool(&wire, function));
            }
            ToolSpec::Namespace(namespace) => {
                for nested in &namespace.tools {
                    match nested {
                        ResponsesApiNamespaceTool::Function(function) => {
                            let wire = output.register(Some(&namespace.name), &function.name);
                            output.definitions.push(chat_function_tool(&wire, function));
                        }
                        ResponsesApiNamespaceTool::Custom(freeform) => {
                            warn!(
                                "Chat Completions cannot expose freeform tool '{}'; omitting it",
                                freeform.name
                            );
                        }
                    }
                }
            }
            ToolSpec::Freeform(freeform) => {
                warn!(
                    "Chat Completions cannot expose freeform tool '{}'; omitting it",
                    freeform.name
                );
            }
            ToolSpec::ToolSearch { .. } | ToolSpec::WebSearch { .. } => {
                debug!("Responses-only tool omitted from Chat Completions tool list");
            }
        }
    }
    output
}

fn chat_function_tool(name: &str, function: &ResponsesApiTool) -> Value {
    serde_json::json!({
        "type": "function",
        "function": {
            "name": name,
            "description": function.description,
            "parameters": function.parameters,
            "strict": function.strict,
        }
    })
}

/// Returns raw JSON that can be embedded directly in a Responses API request.
pub fn create_tools_raw_json_for_responses_api(
    tools: &[ToolSpec],
) -> Result<Arc<RawValue>, serde_json::Error> {
    serde_json::value::to_raw_value(tools).map(Arc::from)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResponsesApiWebSearchFilters {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_domains: Option<Vec<String>>,
}

impl From<ConfigWebSearchFilters> for ResponsesApiWebSearchFilters {
    fn from(filters: ConfigWebSearchFilters) -> Self {
        Self {
            allowed_domains: filters.allowed_domains,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResponsesApiWebSearchUserLocation {
    #[serde(rename = "type")]
    pub r#type: WebSearchUserLocationType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
}

impl From<ConfigWebSearchUserLocation> for ResponsesApiWebSearchUserLocation {
    fn from(user_location: ConfigWebSearchUserLocation) -> Self {
        Self {
            r#type: user_location.r#type,
            country: user_location.country,
            region: user_location.region,
            city: user_location.city,
            timezone: user_location.timezone,
        }
    }
}

#[cfg(test)]
#[path = "tool_spec_tests.rs"]
mod tests;
