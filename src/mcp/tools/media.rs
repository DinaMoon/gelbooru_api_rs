//! MCP tools for downloading and saving Gelbooru post media files.
//!
//! Covers streaming byte downloads ([`GelbooruClient::download`]), direct disk writes
//! ([`GelbooruClient::save_file`]), and (when `download` is enabled) the high-level
//! [`Downloader::download_post`][crate::download::Downloader::download_post] with local MD5 caching.

use base64::Engine as _;
use rmcp::model::{CallToolResult, Tool};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::client::GelbooruClient;
#[cfg(feature = "download")]
use crate::download::DownloadProgress;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::McpConfig;
use crate::mcp::tools::{
    build_tool, mutable_annotations, ok_json, parse_args, require_non_empty, resolve_file_path,
};
use crate::models::post::Post;
use crate::reqwest;

/// Base name of the post media download tool.
const TOOL_POSTS_DOWNLOAD: &str = "posts_download";

/// Checks whether the base tool name belongs to the `Media` group.
pub(crate) fn handles(raw_name: &str) -> bool {
    raw_name == TOOL_POSTS_DOWNLOAD
}

/// Action performed by the `posts_download` MCP tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MediaAction {
    /// Downloads the media into memory and returns it encoded as Base64.
    DownloadBase64,
    /// Downloads the media and writes it to the specified `path`.
    SaveFile,
    /// Downloads the post using [`Downloader::download_post`][crate::download::Downloader::download_post] with MD5 caching.
    #[cfg(feature = "download")]
    SavePost,
}

impl MediaAction {
    /// Canonical string values accepted for the `action` parameter.
    const VARIANTS: &'static [&'static str] = &[
        "download_base64",
        "save_file",
        #[cfg(feature = "download")]
        "save_post",
    ];
}

/// Media asset size variant selectable on a [`Post`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum MediaVariant {
    /// Full-resolution original file (`file_url`).
    #[default]
    Original,
    /// Resized sample image (`sample_url`).
    Sample,
    /// Thumbnail preview image (`preview_url`).
    Preview,
}

impl MediaVariant {
    /// Canonical string values accepted for the `variant` parameter.
    const VARIANTS: &'static [&'static str] = &["original", "sample", "preview"];

    /// Returns the canonical lowercase string name of this variant.
    const fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Sample => "sample",
            Self::Preview => "preview",
        }
    }
}

/// Returns MCP tool definitions for media downloads.
pub(crate) fn definitions(config: &McpConfig) -> Vec<Tool> {
    #[cfg(feature = "download")]
    let description = crate::tr!("gelbooru-mcp-tool-posts-download-desc-with-download");
    #[cfg(not(feature = "download"))]
    let description = crate::tr!("gelbooru-mcp-tool-posts-download-desc-no-download");

    #[allow(unused_mut)]
    let mut properties = serde_json::Map::new();
    properties.insert(
        "action".to_string(),
        json!({
            "type": "string",
            "enum": MediaAction::VARIANTS,
            "description": crate::tr!("gelbooru-mcp-schema-media-action")
        }),
    );
    properties.insert(
        "post_id".to_string(),
        json!({
            "type": "integer",
            "minimum": 1,
            "description": crate::tr!("gelbooru-mcp-schema-media-post-id")
        }),
    );
    properties.insert(
        "variant".to_string(),
        json!({
            "type": "string",
            "enum": MediaVariant::VARIANTS,
            "description": crate::tr!("gelbooru-mcp-schema-media-variant")
        }),
    );
    properties.insert(
        "path".to_string(),
        json!({
            "type": "string",
            "description": crate::tr!("gelbooru-mcp-schema-media-path")
        }),
    );
    #[cfg(feature = "download")]
    properties.insert(
        "dir".to_string(),
        json!({
            "type": "string",
            "description": crate::tr!("gelbooru-mcp-schema-media-dir")
        }),
    );

    vec![build_tool(
        config,
        TOOL_POSTS_DOWNLOAD,
        crate::tr!("gelbooru-mcp-tool-posts-download-title"),
        description,
        json!({
            "type": "object",
            "properties": Value::Object(properties),
            "required": ["action", "post_id"],
            "additionalProperties": false
        }),
        mutable_annotations(false),
    )]
}

/// Executes a call to the `posts_download` tool.
pub(crate) async fn call(
    client: &GelbooruClient,
    config: &McpConfig,
    raw_name: &str,
    args: Value,
) -> Result<CallToolResult> {
    if raw_name != TOOL_POSTS_DOWNLOAD {
        return Ok(ok_json(&json!({})));
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Params {
        action: MediaAction,
        post_id: u64,
        variant: Option<MediaVariant>,
        path: Option<String>,
        #[cfg(feature = "download")]
        dir: Option<String>,
    }

    let p: Params = parse_args(args)?;
    let post = client.api().posts().get_by_id(p.post_id).await?;
    let selected_variant = p.variant.unwrap_or_default();

    match p.action {
        MediaAction::DownloadBase64 => {
            let (variant, url) = select_variant_url(&post, selected_variant)?;
            let request = client
                .http
                .get(&url)
                .header(reqwest::header::REFERER, "https://gelbooru.com/");
            let bytes = client.download(request).await?;

            if is_html_or_xml_stub(&bytes) {
                return Err(GelbooruError::ApiError {
                    status: 200,
                    message: "GELBOORU_CDN_RETURNED_HTML".to_string(),
                });
            }

            if let Some(limit) = config.max_download_bytes
                && bytes.len() > limit
            {
                return Err(GelbooruError::Config(crate::tr!(
                    "gelbooru-mcp-download-size-exceeded",
                    "size" => bytes.len(),
                    "limit" => limit
                )));
            }

            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Ok(ok_json(&json!({
                "post_id": post.id,
                "variant": variant,
                "url": url,
                "md5": post.hash,
                "size_bytes": bytes.len(),
                "encoding": "base64",
                "data_base64": encoded,
            })))
        }
        MediaAction::SaveFile => {
            let raw_path = require_non_empty(p.path.as_deref(), "path")?;
            let target = resolve_file_path(config, raw_path, "posts_download(save_file)")?;
            if let Some(parent) = target.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }

            let (variant, url) = select_variant_url(&post, selected_variant)?;
            let request = client
                .http
                .get(&url)
                .header(reqwest::header::REFERER, "https://gelbooru.com/");
            client.save_file(request, &target).await?;

            Ok(ok_json(&json!({
                "saved": true,
                "post_id": post.id,
                "variant": variant,
                "url": url,
                "path": target,
            })))
        }
        #[cfg(feature = "download")]
        MediaAction::SavePost => {
            let raw_dir = match p.dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(d) => d,
                None if config.allowed_dir.is_some() => ".",
                None => {
                    return Err(GelbooruError::Config(crate::tr!(
                        "gelbooru-mcp-save-post-dir-required"
                    )));
                }
            };
            let target_dir = resolve_file_path(config, raw_dir, "posts_download(save_post)")?;
            let result = client
                .downloader()
                .download_post::<fn(DownloadProgress)>(&post, &target_dir, None)
                .await?;

            Ok(ok_json(&json!({
                "saved": true,
                "post_id": post.id,
                "md5": post.hash,
                "path": result.path,
                "is_new": result.is_new,
                "size_bytes": result.size,
            })))
        }
    }
}

/// Selects the post media URL matching the requested [`MediaVariant`].
///
/// # Arguments
///
/// * `post` — Target [`Post`] model containing media URLs.
/// * `variant` — Requested media variant ([`MediaVariant`]).
///
/// # Returns
///
/// A tuple `(variant_name, url)` for the resolved asset.
///
/// # Errors
///
/// Returns [`GelbooruError::NotFound`] if the requested variant URL is absent or empty.
fn select_variant_url(post: &Post, variant: MediaVariant) -> Result<(&'static str, String)> {
    match variant {
        MediaVariant::Original => {
            if post.file_url.trim().is_empty() {
                return Err(GelbooruError::NotFound);
            }
            Ok((variant.as_str(), post.file_url.clone()))
        }
        MediaVariant::Sample => {
            let url = post
                .sample_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or(GelbooruError::NotFound)?;
            Ok((variant.as_str(), url.to_string()))
        }
        MediaVariant::Preview => {
            let url = post
                .preview_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or(GelbooruError::NotFound)?;
            Ok((variant.as_str(), url.to_string()))
        }
    }
}

/// Detects HTML/XML error stubs returned by the CDN on access failures.
fn is_html_or_xml_stub(bytes: &[u8]) -> bool {
    bytes.starts_with(b"<!") || bytes.starts_with(b"<html") || bytes.starts_with(b"<?xml")
}
