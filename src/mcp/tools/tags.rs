//! MCP tools for working with Gelbooru tag metadata and autocomplete.
//!
//! Covers [`TagsRoutes::get_list`][crate::api::tags::TagsRoutes::get_list]
//! (`/index.php?page=dapi&s=tag&q=index`) and
//! [`TagsRoutes::autocomplete`][crate::api::tags::TagsRoutes::autocomplete]
//! (`/index.php?page=autocomplete2`).

use rmcp::model::{CallToolResult, Tool};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::enums::{SortOrder, TagSortField};
use crate::api::filters::TagFilters;
use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::McpConfig;
use crate::mcp::tools::{
    OutputFormat, build_tool, enum_schema, ok_json, output_format_schema, parse_args,
    read_only_annotations, require_non_empty, string_array_schema,
};

/// Base name of the tag metadata search tool.
const TOOL_TAGS_SEARCH: &str = "tags_search";
/// Base name of the fast tag autocomplete tool.
const TOOL_TAGS_AUTOCOMPLETE: &str = "tags_autocomplete";

/// Checks whether the base tool name belongs to the `Tags` group.
pub(crate) fn handles(raw_name: &str) -> bool {
    matches!(raw_name, TOOL_TAGS_SEARCH | TOOL_TAGS_AUTOCOMPLETE)
}

/// Returns MCP tool definitions for tags.
pub(crate) fn definitions(config: &McpConfig) -> Vec<Tool> {
    vec![
        build_tool(
            config,
            TOOL_TAGS_SEARCH,
            crate::tr!("gelbooru-mcp-tool-tags-search-title"),
            crate::tr!("gelbooru-mcp-tool-tags-search-desc"),
            json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "minimum": 1, "description": crate::tr!("gelbooru-mcp-schema-tag-limit") },
                    "id": { "type": "integer", "minimum": 1, "description": crate::tr!("gelbooru-mcp-schema-tag-id") },
                    "after_id": { "type": "integer", "minimum": 0, "description": crate::tr!("gelbooru-mcp-schema-tag-after-id") },
                    "name": { "type": "string", "description": crate::tr!("gelbooru-mcp-schema-tag-name") },
                    "names": string_array_schema(crate::tr!("gelbooru-mcp-schema-tag-names")),
                    "name_pattern": { "type": "string", "description": crate::tr!("gelbooru-mcp-schema-tag-name-pattern") },
                    "order": enum_schema(SortOrder::VARIANTS, crate::tr!("gelbooru-mcp-schema-tag-order")),
                    "orderby": enum_schema(TagSortField::VARIANTS, crate::tr!("gelbooru-mcp-schema-tag-orderby")),
                    "format": output_format_schema()
                },
                "additionalProperties": false
            }),
            read_only_annotations(),
        ),
        build_tool(
            config,
            TOOL_TAGS_AUTOCOMPLETE,
            crate::tr!("gelbooru-mcp-tool-tags-autocomplete-title"),
            crate::tr!("gelbooru-mcp-tool-tags-autocomplete-desc"),
            json!({
                "type": "object",
                "properties": {
                    "term": {
                        "type": "string",
                        "description": crate::tr!("gelbooru-mcp-schema-tag-autocomplete-term")
                    },
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "description": crate::tr!("gelbooru-mcp-schema-tag-autocomplete-limit")
                    }
                },
                "required": ["term"],
                "additionalProperties": false
            }),
            read_only_annotations(),
        ),
    ]
}

/// Executes a tool call from the `Tags` group.
pub(crate) async fn call(
    client: &GelbooruClient,
    _config: &McpConfig,
    raw_name: &str,
    args: Value,
) -> Result<CallToolResult> {
    match raw_name {
        TOOL_TAGS_SEARCH => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Params {
                limit: Option<u32>,
                id: Option<u64>,
                after_id: Option<u64>,
                name: Option<String>,
                names: Option<Vec<String>>,
                name_pattern: Option<String>,
                order: Option<SortOrder>,
                orderby: Option<TagSortField>,
                format: Option<OutputFormat>,
            }

            let p: Params = parse_args(args)?;
            let format = p.format.unwrap_or_default();
            let mut filters = TagFilters::new();

            if let Some(limit) = p.limit {
                if limit == 0 {
                    return Err(GelbooruError::Config(crate::tr!(
                        "gelbooru-mcp-limit-positive"
                    )));
                }
                filters = filters.with_limit(limit);
            }
            if let Some(id) = p.id {
                filters = filters.with_id(id);
            }
            if let Some(after_id) = p.after_id {
                filters = filters.with_after_id(after_id);
            }
            if let Some(name) = p.name.as_deref() {
                let trimmed = require_non_empty(Some(name), "name")?;
                filters = filters.with_name(trimmed);
            }
            if let Some(names) = &p.names {
                let cleaned: Vec<&str> = names
                    .iter()
                    .map(String::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                if !cleaned.is_empty() {
                    filters = filters.with_names(&cleaned);
                }
            }
            if let Some(pattern) = p.name_pattern.as_deref() {
                let trimmed = require_non_empty(Some(pattern), "name_pattern")?;
                filters = filters.with_name_pattern(trimmed);
            }
            if let Some(order) = p.order {
                filters = filters.with_order(order);
            }
            if let Some(orderby) = p.orderby {
                filters = filters.with_sorting(orderby);
            }

            let response = client.api().tags().get_list(filters).await?;
            match format {
                OutputFormat::Json => Ok(ok_json(&json!({
                    "attributes": response.attributes,
                    "count": response.data.len(),
                    "tags": response.data,
                }))),
                OutputFormat::Xml => Ok(ok_json(&json!({
                    "format": "xml",
                    "attributes": response.attributes,
                    "count": response.data.len(),
                    "xml": response.to_xml().to_string(),
                }))),
            }
        }
        TOOL_TAGS_AUTOCOMPLETE => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Params {
                term: String,
                limit: Option<u32>,
            }

            let p: Params = parse_args(args)?;
            let term = require_non_empty(Some(&p.term), "term")?;
            let limit = p.limit.unwrap_or(10);
            if limit == 0 {
                return Err(GelbooruError::Config(crate::tr!(
                    "gelbooru-mcp-limit-positive"
                )));
            }

            let suggestions = client.api().tags().autocomplete(term, limit).await?;
            Ok(ok_json(&json!({
                "term": term,
                "total": suggestions.len(),
                "suggestions": suggestions,
            })))
        }
        _ => Ok(ok_json(&json!({}))),
    }
}
