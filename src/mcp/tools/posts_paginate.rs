//! MCP tool for sequential cursor-based post pagination (`experimental`).
//!
//! Wraps [`PostsRoutes::paginate`][crate::api::posts::PostsRoutes::paginate] and
//! [`PostPaginator`][crate::api::posts::PostPaginator], allowing multiple pages to be
//! fetched in a single call without hitting Gelbooru's `"Too deep"` offset wall.

use rmcp::model::{CallToolResult, Tool};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::filters::Comparison;
use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::McpConfig;
use crate::mcp::tools::posts::{PostSearchParams, build_post_filters, post_filter_properties};
use crate::mcp::tools::{
    OutputFormat, build_tool, ok_json, output_format_schema, parse_args, read_only_annotations,
};
use crate::models::common::{GelbooruResponse, PaginationAttributes};

/// Base name of the cursor-based post pagination tool.
const TOOL_POSTS_PAGINATE: &str = "posts_paginate";
/// Maximum number of pages fetched in a single `posts_paginate` call.
const MAX_PAGES_PER_CALL: u32 = 20;

/// Input parameters for `posts_paginate`.
#[derive(Debug, Deserialize)]
struct PaginateParams {
    /// Shared post filtering parameters.
    #[serde(flatten)]
    search: PostSearchParams,
    /// Maximum number of pages to fetch in one call (default `2`, up to `20`).
    max_pages: Option<u32>,
}

/// Checks whether the base tool name belongs to the `Experimental` group.
pub(crate) fn handles(raw_name: &str) -> bool {
    raw_name == TOOL_POSTS_PAGINATE
}

/// Returns definitions of experimental MCP tools (`posts_paginate`).
pub(crate) fn definitions(config: &McpConfig) -> Vec<Tool> {
    let mut props = post_filter_properties();
    props.insert(
        "max_pages".to_string(),
        json!({
            "type": "integer",
            "minimum": 1,
            "maximum": MAX_PAGES_PER_CALL,
            "description": crate::tr!("gelbooru-mcp-schema-paginate-max-pages")
        }),
    );
    props.insert("format".to_string(), output_format_schema());

    vec![build_tool(
        config,
        TOOL_POSTS_PAGINATE,
        crate::tr!("gelbooru-mcp-tool-posts-paginate-title"),
        crate::tr!("gelbooru-mcp-tool-posts-paginate-desc"),
        json!({
            "type": "object",
            "properties": Value::Object(props),
            "additionalProperties": false
        }),
        read_only_annotations(),
    )]
}

/// Executes a call to the `posts_paginate` tool.
pub(crate) async fn call(
    client: &GelbooruClient,
    _config: &McpConfig,
    raw_name: &str,
    args: Value,
) -> Result<CallToolResult> {
    if raw_name != TOOL_POSTS_PAGINATE {
        return Ok(ok_json(&json!({})));
    }

    let params: PaginateParams = parse_args(args)?;
    let max_pages = params.max_pages.unwrap_or(2);
    if max_pages == 0 || max_pages > MAX_PAGES_PER_CALL {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-max-pages-range",
            "max" => MAX_PAGES_PER_CALL
        )));
    }

    let format = params.search.format.unwrap_or_default();
    let filters = build_post_filters(&params.search)?;
    let tags_query = filters.tags_query.clone();
    let direction = filters.id_cursor_direction();

    let mut paginator = client.api().posts().paginate(filters);
    let mut collected = Vec::new();
    let mut pages_fetched = 0_u32;
    let mut last_attributes: Option<PaginationAttributes> = None;

    while pages_fetched < max_pages {
        let Some(page) = paginator.next_page().await? else {
            break;
        };
        pages_fetched += 1;
        last_attributes = Some(page.attributes);
        collected.extend(page.data);
    }

    let finished = paginator.is_finished();
    let last_post_id = collected.last().map(|p| p.id);
    let next_cursor = match (finished, direction, last_post_id) {
        (false, Some(dir), Some(pivot_id)) => Some(json!({
            "comparison": match dir {
                Comparison::Less => "<",
                Comparison::LessOrEqual => "<=",
                Comparison::Greater => ">",
                Comparison::GreaterOrEqual => ">=",
                Comparison::Equal => "=",
            },
            "pivot_id": pivot_id,
        })),
        _ => None,
    };

    match format {
        OutputFormat::Xml => {
            let attrs = last_attributes.unwrap_or(PaginationAttributes {
                limit: collected.len() as u32,
                offset: 0,
                count: collected.len() as u32,
            });
            let wrapped = GelbooruResponse {
                attributes: attrs,
                data: collected,
            };
            Ok(ok_json(&json!({
                "format": "xml",
                "pages_fetched": pages_fetched,
                "finished": finished,
                "tags_query": tags_query,
                "last_post_id": last_post_id,
                "next_cursor": next_cursor,
                "count": wrapped.data.len(),
                "xml": wrapped.to_xml().to_string(),
            })))
        }
        OutputFormat::Json => Ok(ok_json(&json!({
            "pages_fetched": pages_fetched,
            "finished": finished,
            "tags_query": tags_query,
            "last_post_id": last_post_id,
            "next_cursor": next_cursor,
            "attributes": last_attributes,
            "count": collected.len(),
            "posts": collected,
        }))),
    }
}
