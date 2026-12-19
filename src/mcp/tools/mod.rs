//! MCP tool registry and shared validation/conversion helpers.
//!
//! Aggregates handlers for all Gelbooru API domains:
//! searching and fetching posts ([`posts`]), cursor pagination ([`posts_paginate`]),
//! searching and autocompleting tags ([`tags`]), downloading media ([`media`]),
//! and client diagnostics and configuration ([`client`]).

pub mod client;
pub mod media;
pub mod posts;
#[cfg(feature = "experimental")]
pub mod posts_paginate;
pub mod tags;

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use rmcp::model::{CallToolResult, ContentBlock, JsonObject, Tool, ToolAnnotations};
use serde::{Deserialize, Serialize};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::{McpConfig, McpToolGroup};

// =========================================================================
// TOOL REGISTRY AND DISPATCH
// =========================================================================

/// Output format for post and tag list/detail queries.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OutputFormat {
    /// Structured JSON (default).
    #[default]
    Json,
    /// Formatted XML export via [`GelbooruResponse::to_xml`][crate::models::common::GelbooruResponse::to_xml].
    Xml,
}

impl OutputFormat {
    /// Canonical string values accepted for the `format` parameter.
    pub(crate) const VARIANTS: &'static [&'static str] = &["json", "xml"];
}

/// Collects all MCP tool definitions enabled by the active [`McpConfig`].
pub(crate) fn collect_tools(config: &McpConfig) -> Vec<Tool> {
    let mut tools = Vec::new();

    if config.is_group_enabled(McpToolGroup::Posts) {
        tools.extend(posts::definitions(config));
    }
    #[cfg(feature = "experimental")]
    if config.is_group_enabled(McpToolGroup::Experimental) {
        tools.extend(posts_paginate::definitions(config));
    }
    if config.is_group_enabled(McpToolGroup::Tags) {
        tools.extend(tags::definitions(config));
    }
    if config.is_group_enabled(McpToolGroup::Media) {
        tools.extend(media::definitions(config));
    }
    if config.is_group_enabled(McpToolGroup::Client) {
        tools.extend(client::definitions(config));
    }

    tools
}

/// Finds a tool definition by its exposed (optionally prefixed) name.
pub(crate) fn find_tool(config: &McpConfig, exposed_name: &str) -> Option<Tool> {
    collect_tools(config)
        .into_iter()
        .find(|tool| tool.name.as_ref() == exposed_name)
}

/// Dispatches a tool call by its unprefixed base name.
///
/// Returns `None` if the tool is unknown or disabled by the current [`McpConfig`].
pub(crate) async fn dispatch(
    client: &GelbooruClient,
    config: &McpConfig,
    raw_name: &str,
    args: Value,
) -> Option<Result<CallToolResult>> {
    if posts::handles(raw_name) {
        if !config.is_group_enabled(McpToolGroup::Posts) {
            return None;
        }
        return Some(posts::call(client, config, raw_name, args).await);
    }

    #[cfg(feature = "experimental")]
    if posts_paginate::handles(raw_name) {
        if !config.is_group_enabled(McpToolGroup::Experimental) {
            return None;
        }
        return Some(posts_paginate::call(client, config, raw_name, args).await);
    }

    if tags::handles(raw_name) {
        if !config.is_group_enabled(McpToolGroup::Tags) {
            return None;
        }
        return Some(tags::call(client, config, raw_name, args).await);
    }

    if media::handles(raw_name) {
        if !config.is_group_enabled(McpToolGroup::Media) {
            return None;
        }
        return Some(media::call(client, config, raw_name, args).await);
    }

    if client::handles(raw_name) {
        if !config.is_group_enabled(McpToolGroup::Client) {
            return None;
        }
        return Some(client::call(client, config, raw_name, args).await);
    }

    None
}

// =========================================================================
// SCHEMA AND MCP RESPONSE HELPERS
// =========================================================================

/// Converts a [`serde_json::Value`] JSON Schema into an [`Arc<JsonObject>`] for [`Tool`].
pub(crate) fn schema_object(value: Value) -> Arc<JsonObject> {
    match value {
        Value::Object(map) => Arc::new(map),
        _ => Arc::new(JsonObject::new()),
    }
}

/// Builds annotations metadata for a read-only (non-mutating) tool.
pub(crate) fn read_only_annotations() -> ToolAnnotations {
    ToolAnnotations::new()
        .read_only(true)
        .destructive(false)
        .idempotent(true)
        .open_world(true)
}

/// Builds annotations metadata for a tool that may mutate state or files.
pub(crate) fn mutable_annotations(destructive: bool) -> ToolAnnotations {
    ToolAnnotations::new()
        .read_only(false)
        .destructive(destructive)
        .idempotent(false)
        .open_world(true)
}

/// Constructs a [`Tool`] definition applying the prefix from [`McpConfig`].
pub(crate) fn build_tool(
    config: &McpConfig,
    raw_name: &'static str,
    title: impl Into<String>,
    description: impl Into<String>,
    schema: Value,
    annotations: ToolAnnotations,
) -> Tool {
    Tool::new(
        config.prefixed_name(raw_name),
        description.into(),
        schema_object(schema),
    )
    .with_title(title.into())
    .with_annotations(annotations)
}

/// Deserializes incoming tool arguments into the target struct.
pub(crate) fn parse_args<T: DeserializeOwned>(args: Value) -> Result<T> {
    let normalized = if args.is_null() { json!({}) } else { args };
    serde_json::from_value(normalized).map_err(|e| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-invalid-args",
            "error" => e.to_string()
        ))
    })
}

/// Builds a successful MCP text response containing pretty-printed JSON.
pub(crate) fn ok_json<T: Serialize>(value: &T) -> CallToolResult {
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    CallToolResult::success(vec![ContentBlock::text(text)])
}

/// Builds an error tool response (`isError = true`) visible to both the user and model.
pub(crate) fn error_text(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

/// Returns a JSON Schema fragment describing an array of strings.
pub(crate) fn string_array_schema(description: impl AsRef<str>) -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": description.as_ref()
    })
}

/// Returns a JSON Schema enum fragment backed by a static `VARIANTS` slice.
pub(crate) fn enum_schema(variants: &[&str], description: impl AsRef<str>) -> Value {
    json!({
        "type": "string",
        "enum": variants,
        "description": description.as_ref()
    })
}

/// Returns a JSON Schema fragment for choosing output format (`json` or `xml`).
pub(crate) fn output_format_schema() -> Value {
    enum_schema(
        OutputFormat::VARIANTS,
        crate::tr!("gelbooru-mcp-schema-output-format"),
    )
}

/// Validates that a string parameter is non-empty and returns a trimmed slice.
pub(crate) fn require_non_empty<'a>(value: Option<&'a str>, field: &str) -> Result<&'a str> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            GelbooruError::Config(crate::tr!("gelbooru-mcp-required-param", "field" => field))
        })
}

// =========================================================================
// MCP SECURITY POLICIES
// =========================================================================

/// Verifies permission to execute a mutating operation according to [`McpConfig::allow_mutations`].
pub(crate) fn ensure_mutations_allowed(config: &McpConfig, operation: &str) -> Result<()> {
    if !config.allow_mutations {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-mutations-denied",
            "operation" => operation
        )));
    }
    Ok(())
}

/// Validates and resolves a file or directory path respecting `allow_file_io` and the `allowed_dir` sandbox.
pub(crate) fn resolve_file_path(
    config: &McpConfig,
    raw_path: &str,
    operation: &str,
) -> Result<PathBuf> {
    if !config.allow_file_io {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-file-io-denied",
            "operation" => operation
        )));
    }

    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-path-empty",
            "operation" => operation
        )));
    }

    let requested = PathBuf::from(trimmed);
    let Some(base_dir) = &config.allowed_dir else {
        return Ok(requested);
    };

    if requested
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-path-parent-dir",
            "path" => trimmed,
            "operation" => operation
        )));
    }

    let canon_base = std::fs::canonicalize(base_dir).map_err(|e| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-allowed-dir-unavailable",
            "dir" => base_dir.display().to_string(),
            "error" => e.to_string()
        ))
    })?;

    let combined = if requested.is_absolute() {
        requested
    } else if requested
        .components()
        .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
    {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-invalid-root-path",
            "path" => trimmed,
            "operation" => operation
        )));
    } else {
        canon_base.join(&requested)
    };

    let resolved = canonicalize_existing_prefix(&combined)?;
    if !resolved.starts_with(&canon_base) {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-path-outside-allowed-dir",
            "path" => trimmed,
            "operation" => operation,
            "dir" => canon_base.display().to_string()
        )));
    }

    Ok(resolved)
}

/// Canonicalizes the longest existing prefix of a path and appends the non-existent tail.
fn canonicalize_existing_prefix(path: &Path) -> Result<PathBuf> {
    let mut current = path.to_path_buf();
    let mut tail = Vec::new();

    while !current.exists() {
        let Some(file_name) = current.file_name() else {
            return Err(GelbooruError::Config(crate::tr!(
                "gelbooru-mcp-resolve-base-dir-failed",
                "path" => path.display().to_string()
            )));
        };
        tail.push(file_name.to_os_string());
        if !current.pop() {
            return Err(GelbooruError::Config(crate::tr!(
                "gelbooru-mcp-resolve-parent-dir-failed",
                "path" => path.display().to_string()
            )));
        }
    }

    let mut resolved = std::fs::canonicalize(&current).map_err(|e| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-canonicalize-path-failed",
            "path" => current.display().to_string(),
            "error" => e.to_string()
        ))
    })?;

    for segment in tail.into_iter().rev() {
        resolved.push(segment);
    }

    Ok(resolved)
}
