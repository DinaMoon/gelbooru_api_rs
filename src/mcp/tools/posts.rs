//! MCP tools for searching and fetching Gelbooru posts (`/index.php?page=dapi&s=post&q=index`).
//!
//! Covers [`PostsRoutes::get_list`][crate::api::posts::PostsRoutes::get_list],
//! [`PostsRoutes::get_by_id`][crate::api::posts::PostsRoutes::get_by_id], and the full
//! [`PostFilters`] and [`SearchTag`] filter builder API.

use rmcp::model::{CallToolResult, Tool};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::api::enums::{Rating, SortField, SortOrder};
use crate::api::filters::{Comparison, PostFilters, SearchTag};
use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::McpConfig;
use crate::mcp::tools::{
    OutputFormat, build_tool, enum_schema, ok_json, output_format_schema, parse_args,
    read_only_annotations, require_non_empty, string_array_schema,
};
use crate::models::common::{GelbooruResponse, PaginationAttributes};

/// Base name of the post search tool.
const TOOL_POSTS_SEARCH: &str = "posts_search";
/// Base name of the get-post-by-ID tool.
const TOOL_POSTS_GET: &str = "posts_get";

/// Kind of structured search meta-filter accepted in [`SearchTagInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SearchTagKind {
    /// Plain positive tag (`tag`).
    General,
    /// Excluded tag (`-tag`).
    Exclude,
    /// Numeric post ID comparison (`id:<op><n>`).
    Id,
    /// Numeric post score comparison (`score:<op><n>`).
    Score,
    /// Image width comparison in pixels (`width:<op><n>`).
    Width,
    /// Image height comparison in pixels (`height:<op><n>`).
    Height,
    /// File MD5 hash (`md5:<hash>`).
    Md5,
    /// Content age rating (`rating:<value>`).
    Rating,
    /// Uploader username (`user:<owner>`).
    Owner,
    /// Source string (`source:<value>`).
    Source,
    /// Explicit sort directive (`sort:<field>:<order>`).
    Sort,
    /// Random sort directive (`sort:random` or `sort:random:<seed>`).
    SortRandom,
}

impl SearchTagKind {
    /// Canonical string values accepted for `filters[].kind`.
    pub(crate) const VARIANTS: &'static [&'static str] = &[
        "general",
        "exclude",
        "id",
        "score",
        "width",
        "height",
        "md5",
        "rating",
        "owner",
        "source",
        "sort",
        "sort_random",
    ];
}

/// Shared input parameters for post filtering in `posts_search` and `posts_paginate`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PostSearchParams {
    /// Plain search tags.
    pub tags: Option<Vec<String>>,
    /// Excluded tags (`-tag`).
    pub exclude_tags: Option<Vec<String>>,
    /// Content rating filter (`rating:<value>`).
    pub rating: Option<Rating>,
    /// Negated content rating filter (`-rating:<value>`).
    pub exclude_rating: Option<Rating>,
    /// Filter by MD5 hash (`md5:<hash>`).
    pub md5: Option<String>,
    /// Filter by uploader username (`user:<owner>`).
    pub owner: Option<String>,
    /// Filter by source string (`source:<value>`).
    pub source: Option<String>,
    /// Sort field (`sort:<field>:<order>`).
    pub sort_field: Option<SortField>,
    /// Sort order (`asc` or `desc`).
    pub sort_order: Option<SortOrder>,
    /// Enable random sorting (`sort:random`).
    pub sort_random: Option<bool>,
    /// Deterministic seeded random sorting (`sort:random:<seed>`).
    pub sort_random_seed: Option<u32>,
    /// Arbitrary list of structured [`SearchTag`] filters.
    pub filters: Option<Vec<SearchTagInput>>,
    /// Exact numeric post ID (`id` query parameter).
    pub id: Option<u64>,
    /// Maximum posts per page (typically `1..=100`).
    pub limit: Option<u32>,
    /// Page index (`pid`, zero-based).
    pub page: Option<u32>,
    /// ID cursor comparison operator (`experimental`: `with_id_cursor`).
    #[cfg(feature = "experimental")]
    pub cursor_comparison: Option<Comparison>,
    /// Anchor post ID for the cursor (`experimental`: `with_id_cursor`).
    #[cfg(feature = "experimental")]
    pub cursor_id: Option<u64>,
    /// Output format (`json` or `xml`).
    pub format: Option<OutputFormat>,
}

/// Structured description of a single [`SearchTag`] filter in MCP JSON arguments.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SearchTagInput {
    /// Meta-filter kind ([`SearchTagKind`]).
    pub kind: SearchTagKind,
    /// String value (for `general`, `exclude`, `md5`, `rating`, `owner`, `source`).
    pub value: Option<String>,
    /// Numeric comparison operator ([`Comparison`]).
    pub comparison: Option<Comparison>,
    /// Numeric value (for `id`, `score`, `width`, `height`).
    pub number: Option<i64>,
    /// Sort field (for `kind = sort`, [`SortField`]).
    pub sort_field: Option<SortField>,
    /// Sort direction (for `kind = sort`, [`SortOrder`]).
    pub sort_order: Option<SortOrder>,
    /// Random sort seed (for `kind = sort_random`).
    pub seed: Option<u32>,
    /// Negate the filter with `-` ([`SearchTag::not`]).
    #[serde(default)]
    pub negated: bool,
    /// Append wildcard `*` to the tag ([`SearchTag::wildcard`]).
    #[serde(default)]
    pub wildcard: bool,
}

/// Checks whether the base tool name belongs to the `Posts` group.
pub(crate) fn handles(raw_name: &str) -> bool {
    matches!(raw_name, TOOL_POSTS_SEARCH | TOOL_POSTS_GET)
}

/// Returns MCP tool definitions for posts.
pub(crate) fn definitions(config: &McpConfig) -> Vec<Tool> {
    let mut search_props = post_filter_properties();
    search_props.insert("format".to_string(), output_format_schema());

    vec![
        build_tool(
            config,
            TOOL_POSTS_SEARCH,
            crate::tr!("gelbooru-mcp-tool-posts-search-title"),
            crate::tr!("gelbooru-mcp-tool-posts-search-desc"),
            json!({
                "type": "object",
                "properties": Value::Object(search_props),
                "additionalProperties": false
            }),
            read_only_annotations(),
        ),
        build_tool(
            config,
            TOOL_POSTS_GET,
            crate::tr!("gelbooru-mcp-tool-posts-get-title"),
            crate::tr!("gelbooru-mcp-tool-posts-get-desc"),
            json!({
                "type": "object",
                "properties": {
                    "id": {
                        "type": "integer",
                        "minimum": 1,
                        "description": crate::tr!("gelbooru-mcp-schema-posts-get-id")
                    },
                    "format": output_format_schema()
                },
                "required": ["id"],
                "additionalProperties": false
            }),
            read_only_annotations(),
        ),
    ]
}

/// Executes a tool call from the `Posts` group.
pub(crate) async fn call(
    client: &GelbooruClient,
    _config: &McpConfig,
    raw_name: &str,
    args: Value,
) -> Result<CallToolResult> {
    match raw_name {
        TOOL_POSTS_SEARCH => {
            let params: PostSearchParams = parse_args(args)?;
            let format = params.format.unwrap_or_default();
            let filters = build_post_filters(&params)?;
            let tags_query = filters.tags_query.clone();

            let response = client.api().posts().get_list(filters.clone()).await?;
            Ok(ok_json(&format_posts_response(
                &response,
                &filters,
                tags_query.as_deref(),
                format,
            )))
        }
        TOOL_POSTS_GET => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Params {
                id: u64,
                format: Option<OutputFormat>,
            }

            let p: Params = parse_args(args)?;
            let format = p.format.unwrap_or_default();
            let post = client.api().posts().get_by_id(p.id).await?;

            match format {
                OutputFormat::Json => Ok(ok_json(&post)),
                OutputFormat::Xml => {
                    let wrapped = GelbooruResponse {
                        attributes: PaginationAttributes {
                            limit: 1,
                            offset: 0,
                            count: 1,
                        },
                        data: vec![post],
                    };
                    Ok(ok_json(&json!({
                        "format": "xml",
                        "id": p.id,
                        "xml": wrapped.to_xml().to_string()
                    })))
                }
            }
        }
        _ => Ok(ok_json(&json!({}))),
    }
}

/// Builds the shared JSON Schema property map for post filtering.
pub(crate) fn post_filter_properties() -> Map<String, Value> {
    let mut map = Map::new();
    map.insert(
        "tags".to_string(),
        string_array_schema(crate::tr!("gelbooru-mcp-schema-post-tags")),
    );
    map.insert(
        "exclude_tags".to_string(),
        string_array_schema(crate::tr!("gelbooru-mcp-schema-post-exclude-tags")),
    );
    map.insert(
        "rating".to_string(),
        enum_schema(
            Rating::VARIANTS,
            crate::tr!("gelbooru-mcp-schema-post-rating"),
        ),
    );
    map.insert(
        "exclude_rating".to_string(),
        enum_schema(
            Rating::VARIANTS,
            crate::tr!("gelbooru-mcp-schema-post-exclude-rating"),
        ),
    );
    map.insert(
        "md5".to_string(),
        json!({ "type": "string", "description": crate::tr!("gelbooru-mcp-schema-post-md5") }),
    );
    map.insert(
        "owner".to_string(),
        json!({ "type": "string", "description": crate::tr!("gelbooru-mcp-schema-post-owner") }),
    );
    map.insert(
        "source".to_string(),
        json!({ "type": "string", "description": crate::tr!("gelbooru-mcp-schema-post-source") }),
    );
    map.insert(
        "sort_field".to_string(),
        enum_schema(
            SortField::VARIANTS,
            crate::tr!("gelbooru-mcp-schema-post-sort-field"),
        ),
    );
    map.insert(
        "sort_order".to_string(),
        enum_schema(
            SortOrder::VARIANTS,
            crate::tr!("gelbooru-mcp-schema-post-sort-order"),
        ),
    );
    map.insert(
        "sort_random".to_string(),
        json!({ "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-post-sort-random") }),
    );
    map.insert(
        "sort_random_seed".to_string(),
        json!({
            "type": "integer",
            "minimum": 0,
            "description": crate::tr!("gelbooru-mcp-schema-post-sort-random-seed")
        }),
    );
    map.insert(
        "filters".to_string(),
        json!({
            "type": "array",
            "description": crate::tr!("gelbooru-mcp-schema-post-filters"),
            "items": {
                "type": "object",
                "properties": {
                    "kind": enum_schema(SearchTagKind::VARIANTS, crate::tr!("gelbooru-mcp-schema-post-filter-kind")),
                    "value": { "type": "string", "description": crate::tr!("gelbooru-mcp-schema-post-filter-value") },
                    "comparison": enum_schema(Comparison::VARIANTS, crate::tr!("gelbooru-mcp-schema-post-filter-comparison")),
                    "number": { "type": "integer", "description": crate::tr!("gelbooru-mcp-schema-post-filter-number") },
                    "sort_field": enum_schema(SortField::VARIANTS, crate::tr!("gelbooru-mcp-schema-post-filter-sort-field")),
                    "sort_order": enum_schema(SortOrder::VARIANTS, crate::tr!("gelbooru-mcp-schema-post-filter-sort-order")),
                    "seed": { "type": "integer", "minimum": 0, "description": crate::tr!("gelbooru-mcp-schema-post-filter-seed") },
                    "negated": { "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-post-filter-negated") },
                    "wildcard": { "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-post-filter-wildcard") }
                },
                "required": ["kind"],
                "additionalProperties": false
            }
        }),
    );
    map.insert(
        "id".to_string(),
        json!({ "type": "integer", "minimum": 1, "description": crate::tr!("gelbooru-mcp-schema-post-id") }),
    );
    map.insert(
        "limit".to_string(),
        json!({ "type": "integer", "minimum": 1, "maximum": 100, "description": crate::tr!("gelbooru-mcp-schema-post-limit") }),
    );
    map.insert(
        "page".to_string(),
        json!({ "type": "integer", "minimum": 0, "description": crate::tr!("gelbooru-mcp-schema-post-page") }),
    );

    #[cfg(feature = "experimental")]
    {
        map.insert(
            "cursor_comparison".to_string(),
            enum_schema(
                Comparison::VARIANTS,
                crate::tr!("gelbooru-mcp-schema-post-cursor-comparison"),
            ),
        );
        map.insert(
            "cursor_id".to_string(),
            json!({
                "type": "integer",
                "minimum": 0,
                "description": crate::tr!("gelbooru-mcp-schema-post-cursor-id")
            }),
        );
    }

    map
}

/// Builds [`PostFilters`] from MCP JSON arguments.
pub(crate) fn build_post_filters(params: &PostSearchParams) -> Result<PostFilters> {
    let mut filters = PostFilters::new();

    if let Some(limit) = params.limit {
        if limit == 0 {
            return Err(GelbooruError::Config(crate::tr!("gelbooru-mcp-limit-positive")));
        }
        filters = filters.with_limit(limit);
    }

    if let Some(page) = params.page {
        filters = filters.with_page(page);
    }

    if let Some(id) = params.id {
        filters = filters.with_id(id);
    }

    if let Some(tags) = &params.tags {
        let cleaned: Vec<&str> = tags
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if !cleaned.is_empty() {
            filters = filters.with_tags(&cleaned);
        }
    }

    if let Some(exclude_tags) = &params.exclude_tags {
        for tag in exclude_tags {
            let trimmed = tag.trim();
            if !trimmed.is_empty() {
                filters = filters.with_filter(SearchTag::exclude(trimmed));
            }
        }
    }

    if let Some(rating) = params.rating.clone() {
        filters = filters.with_filter(SearchTag::rating(rating));
    }

    if let Some(exclude_rating) = params.exclude_rating.clone() {
        filters = filters.with_filter(SearchTag::rating(exclude_rating).not());
    }

    if let Some(md5) = params.md5.as_deref() {
        let trimmed = require_non_empty(Some(md5), "md5")?;
        filters = filters.with_filter(SearchTag::md5(trimmed));
    }

    if let Some(owner) = params.owner.as_deref() {
        let trimmed = require_non_empty(Some(owner), "owner")?;
        filters = filters.with_filter(SearchTag::owner(trimmed));
    }

    if let Some(source) = params.source.as_deref() {
        let trimmed = require_non_empty(Some(source), "source")?;
        filters = filters.with_filter(SearchTag::source(trimmed));
    }

    if let Some(field) = params.sort_field.clone() {
        let order = params.sort_order.clone().unwrap_or(SortOrder::Desc);
        filters = filters.with_filter(SearchTag::sort(field, order));
    } else if params.sort_order.is_some() {
        return Err(GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-sort-order-requires-field"
        )));
    }

    if let Some(seed) = params.sort_random_seed {
        filters = filters.with_filter(SearchTag::sort_random_with_seed(seed));
    } else if params.sort_random == Some(true) {
        filters = filters.with_filter(SearchTag::sort_random());
    }

    if let Some(extra) = &params.filters {
        let mut built = Vec::with_capacity(extra.len());
        for item in extra {
            built.push(build_search_tag(item)?);
        }
        filters = filters.with_filters(built);
    }

    #[cfg(feature = "experimental")]
    {
        match (params.cursor_comparison, params.cursor_id) {
            (Some(cmp), Some(pivot_id)) => {
                filters = filters.with_id_cursor(cmp, pivot_id);
            }
            (None, Some(pivot_id)) => {
                filters = filters.with_id_less_than(pivot_id);
            }
            (Some(_), None) => {
                return Err(GelbooruError::Config(crate::tr!(
                    "gelbooru-mcp-cursor-comparison-requires-id"
                )));
            }
            (None, None) => {}
        }
    }

    Ok(filters)
}

/// Formats a [`GelbooruResponse<Post>`] result as JSON (or wrapped XML string).
pub(crate) fn format_posts_response(
    response: &crate::models::common::GelbooruResponse<crate::models::post::Post>,
    filters: &PostFilters,
    tags_query: Option<&str>,
    format: OutputFormat,
) -> Value {
    match format {
        OutputFormat::Xml => json!({
            "format": "xml",
            "attributes": response.attributes,
            "count": response.data.len(),
            "tags_query": tags_query,
            "xml": response.to_xml().to_string(),
        }),
        OutputFormat::Json => {
            let obj = json!({
                "attributes": response.attributes,
                "count": response.data.len(),
                "tags_query": tags_query,
                "posts": response.data,
            });

            #[cfg(feature = "experimental")]
            {
                let mut obj = obj;
                let next_cursor = filters
                    .next_cursor_from_posts(&response.data)
                    .and_then(|_| {
                        let dir = filters.id_cursor_direction()?;
                        let last_id = response.data.last()?.id;
                        Some(json!({
                            "comparison": match dir {
                                Comparison::Less => "<",
                                Comparison::LessOrEqual => "<=",
                                Comparison::Greater => ">",
                                Comparison::GreaterOrEqual => ">=",
                                Comparison::Equal => "=",
                            },
                            "pivot_id": last_id,
                        }))
                    });
                obj["next_cursor"] = next_cursor.unwrap_or(Value::Null);
                obj
            }

            #[cfg(not(feature = "experimental"))]
            {
                let _ = filters;
                obj
            }
        }
    }
}

/// Converts a structured [`SearchTagInput`] object into a [`SearchTag`].
fn build_search_tag(input: &SearchTagInput) -> Result<SearchTag> {
    let mut tag = match input.kind {
        SearchTagKind::General => {
            let v = require_non_empty(input.value.as_deref(), "filters[].value")?;
            SearchTag::general(v)
        }
        SearchTagKind::Exclude => {
            let v = require_non_empty(input.value.as_deref(), "filters[].value")?;
            SearchTag::exclude(v)
        }
        SearchTagKind::Id => {
            let cmp = input.comparison.unwrap_or(Comparison::Equal);
            let num = require_non_negative_u64(input.number, "filters[].number (id)")?;
            SearchTag::id(cmp, num)
        }
        SearchTagKind::Score => {
            let cmp = input.comparison.unwrap_or(Comparison::Equal);
            let num = input.number.ok_or_else(|| {
                GelbooruError::Config(crate::tr!("gelbooru-mcp-score-requires-number"))
            })?;
            let score = i32::try_from(num).map_err(|_| {
                GelbooruError::Config(crate::tr!(
                    "gelbooru-mcp-score-out-of-range",
                    "value" => num
                ))
            })?;
            SearchTag::score(cmp, score)
        }
        SearchTagKind::Width => {
            let cmp = input.comparison.unwrap_or(Comparison::Equal);
            let num = require_non_negative_u32(input.number, "filters[].number (width)")?;
            SearchTag::width(cmp, num)
        }
        SearchTagKind::Height => {
            let cmp = input.comparison.unwrap_or(Comparison::Equal);
            let num = require_non_negative_u32(input.number, "filters[].number (height)")?;
            SearchTag::height(cmp, num)
        }
        SearchTagKind::Md5 => {
            let v = require_non_empty(input.value.as_deref(), "filters[].value")?;
            SearchTag::md5(v)
        }
        SearchTagKind::Rating => {
            let v = require_non_empty(input.value.as_deref(), "filters[].value")?;
            let parsed: Rating = serde_json::from_value(Value::String(v.to_string())).map_err(
                |e| {
                    GelbooruError::Config(crate::tr!(
                        "gelbooru-mcp-invalid-rating",
                        "rating" => v,
                        "error" => e.to_string()
                    ))
                },
            )?;
            SearchTag::rating(parsed)
        }
        SearchTagKind::Owner => {
            let v = require_non_empty(input.value.as_deref(), "filters[].value")?;
            SearchTag::owner(v)
        }
        SearchTagKind::Source => {
            let v = require_non_empty(input.value.as_deref(), "filters[].value")?;
            SearchTag::source(v)
        }
        SearchTagKind::Sort => {
            let parsed_field = input.sort_field.clone().ok_or_else(|| {
                GelbooruError::Config(crate::tr!(
                    "gelbooru-mcp-required-param",
                    "field" => "filters[].sort_field"
                ))
            })?;
            let parsed_order = input.sort_order.clone().unwrap_or(SortOrder::Desc);
            SearchTag::sort(parsed_field, parsed_order)
        }
        SearchTagKind::SortRandom => match input.seed {
            Some(seed) => SearchTag::sort_random_with_seed(seed),
            None => SearchTag::sort_random(),
        },
    };

    if input.negated {
        tag = tag.not();
    }
    if input.wildcard {
        tag = tag.wildcard();
    }
    Ok(tag)
}

fn require_non_negative_u64(val: Option<i64>, field: &str) -> Result<u64> {
    let n = val.ok_or_else(|| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-filter-requires-number",
            "field" => field
        ))
    })?;
    u64::try_from(n).map_err(|_| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-value-negative",
            "field" => field,
            "value" => n
        ))
    })
}

fn require_non_negative_u32(val: Option<i64>, field: &str) -> Result<u32> {
    let n = val.ok_or_else(|| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-filter-requires-number",
            "field" => field
        ))
    })?;
    u32::try_from(n).map_err(|_| {
        GelbooruError::Config(crate::tr!(
            "gelbooru-mcp-value-u32-out-of-range",
            "field" => field,
            "value" => n
        ))
    })
}
