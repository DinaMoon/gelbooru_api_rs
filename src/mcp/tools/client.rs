//! MCP tools for inspecting and dynamically configuring [`GelbooruClient`].
//!
//! Covers reading authentication status, base URL, response size limit, and offset-bypass
//! settings (`client_status`), as well as updating them at runtime (`client_configure`) via
//! [`GelbooruClient::set_auth`], [`GelbooruClient::set_requests_per_second`],
//! [`GelbooruClient::set_requests_per_minute`], [`GelbooruClient::set_limits_bulk`],
//! [`GelbooruClient::set_timeout`], [`GelbooruClient::set_max_response_size`],
//! and (with the `experimental` feature) [`GelbooruClient::set_offset_bypass`] and [`GelbooruClient::set_offset_limit`].

use std::time::Duration;

use rmcp::model::{CallToolResult, Tool};
use secrecy::ExposeSecret;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::McpConfig;
use crate::mcp::tools::{
    build_tool, ensure_mutations_allowed, mutable_annotations, ok_json, parse_args,
    read_only_annotations,
};

/// Base name of the client diagnostics tool.
const TOOL_CLIENT_STATUS: &str = "client_status";
/// Base name of the dynamic client configuration tool.
const TOOL_CLIENT_CONFIGURE: &str = "client_configure";

/// Checks whether the base tool name belongs to the `Client` group.
pub(crate) fn handles(raw_name: &str) -> bool {
    matches!(raw_name, TOOL_CLIENT_STATUS | TOOL_CLIENT_CONFIGURE)
}

/// Returns MCP tool definitions for client management.
pub(crate) fn definitions(config: &McpConfig) -> Vec<Tool> {
    #[allow(unused_mut)]
    let mut cfg_props = serde_json::Map::new();
    cfg_props.insert(
        "api_key".to_string(),
        json!({ "type": "string", "description": crate::tr!("gelbooru-mcp-schema-client-api-key") }),
    );
    cfg_props.insert(
        "user_id".to_string(),
        json!({ "type": "string", "description": crate::tr!("gelbooru-mcp-schema-client-user-id") }),
    );
    cfg_props.insert(
        "clear_auth".to_string(),
        json!({ "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-client-clear-auth") }),
    );
    cfg_props.insert(
        "requests_per_second".to_string(),
        json!({ "type": "integer", "minimum": 1, "description": crate::tr!("gelbooru-mcp-schema-client-rps") }),
    );
    cfg_props.insert(
        "requests_per_minute".to_string(),
        json!({ "type": "integer", "minimum": 1, "description": crate::tr!("gelbooru-mcp-schema-client-rpm") }),
    );
    cfg_props.insert(
        "limits".to_string(),
        json!({
            "type": "array",
            "description": crate::tr!("gelbooru-mcp-schema-client-limits"),
            "items": {
                "type": "object",
                "properties": {
                    "requests": { "type": "integer", "minimum": 1 },
                    "window_secs": { "type": "integer", "minimum": 1 }
                },
                "required": ["requests", "window_secs"],
                "additionalProperties": false
            }
        }),
    );
    cfg_props.insert(
        "timeout_secs".to_string(),
        json!({ "type": "integer", "minimum": 1, "description": crate::tr!("gelbooru-mcp-schema-client-timeout-secs") }),
    );
    cfg_props.insert(
        "infinite_timeout".to_string(),
        json!({ "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-client-infinite-timeout") }),
    );
    cfg_props.insert(
        "max_response_size".to_string(),
        json!({ "type": "integer", "minimum": 1024, "description": crate::tr!("gelbooru-mcp-schema-client-max-response-size") }),
    );
    cfg_props.insert(
        "session_label".to_string(),
        json!({ "type": "string", "description": crate::tr!("gelbooru-mcp-schema-client-session-label") }),
    );
    cfg_props.insert(
        "save_session".to_string(),
        json!({ "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-client-save-session") }),
    );

    #[cfg(feature = "experimental")]
    {
        cfg_props.insert(
            "offset_bypass".to_string(),
            json!({ "type": "boolean", "description": crate::tr!("gelbooru-mcp-schema-client-offset-bypass") }),
        );
        cfg_props.insert(
            "offset_limit".to_string(),
            json!({ "type": "integer", "minimum": 0, "description": crate::tr!("gelbooru-mcp-schema-client-offset-limit") }),
        );
    }

    vec![
        build_tool(
            config,
            TOOL_CLIENT_STATUS,
            crate::tr!("gelbooru-mcp-tool-client-status-title"),
            crate::tr!("gelbooru-mcp-tool-client-status-desc"),
            json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            read_only_annotations(),
        ),
        build_tool(
            config,
            TOOL_CLIENT_CONFIGURE,
            crate::tr!("gelbooru-mcp-tool-client-configure-title"),
            crate::tr!("gelbooru-mcp-tool-client-configure-desc"),
            json!({
                "type": "object",
                "properties": Value::Object(cfg_props),
                "additionalProperties": false
            }),
            mutable_annotations(false),
        ),
    ]
}

/// Executes a tool call from the `Client` group.
pub(crate) async fn call(
    client: &GelbooruClient,
    config: &McpConfig,
    raw_name: &str,
    args: Value,
) -> Result<CallToolResult> {
    match raw_name {
        TOOL_CLIENT_STATUS => {
            let _: Value = parse_args(args)?;
            Ok(ok_json(&snapshot_status(client, config)))
        }
        TOOL_CLIENT_CONFIGURE => {
            ensure_mutations_allowed(config, TOOL_CLIENT_CONFIGURE)?;

            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct LimitRuleInput {
                requests: u32,
                window_secs: u64,
            }

            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Params {
                api_key: Option<String>,
                user_id: Option<String>,
                clear_auth: Option<bool>,
                requests_per_second: Option<u32>,
                requests_per_minute: Option<u32>,
                limits: Option<Vec<LimitRuleInput>>,
                timeout_secs: Option<u64>,
                infinite_timeout: Option<bool>,
                max_response_size: Option<usize>,
                session_label: Option<String>,
                save_session: Option<bool>,
                #[cfg(feature = "experimental")]
                offset_bypass: Option<bool>,
                #[cfg(feature = "experimental")]
                offset_limit: Option<u32>,
            }

            let p: Params = parse_args(args)?;

            if p.clear_auth == Some(true) {
                client.set_auth(None::<String>, None::<String>);
            } else {
                if p.api_key.is_some() || p.user_id.is_some() {
                    let existing_key = client
                        .api_key()
                        .map(|k| k.expose_secret().to_string());
                    let existing_uid = client.user_id();

                    let new_key = p
                        .api_key
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or(existing_key);
                    let new_uid = p
                        .user_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or(existing_uid);

                    match (new_key, new_uid) {
                        (Some(k), Some(u)) => client.set_auth(Some(k), Some(u)),
                        _ => {
                            return Err(GelbooruError::Config(crate::tr!(
                                "gelbooru-mcp-auth-both-required"
                            )));
                        }
                    }
                }

                if let Some(raw_label) = p.session_label
                    && let Some(mut session) = client.get_session()
                {
                    let trimmed = raw_label.trim();
                    session.label = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                    client.set_session(Some(session), false).await;
                }
            }

            if p.save_session == Some(true) {
                if !client.session().has_store() {
                    return Err(GelbooruError::Config(crate::tr!(
                        "gelbooru-mcp-session-store-not-configured"
                    )));
                }
                if p.clear_auth == Some(true) {
                    client.session().clear().await?;
                } else {
                    client.session().save().await?;
                }
            }

            if let Some(rules) = p.limits {
                let bulk = rules
                    .into_iter()
                    .map(|r| (r.requests, Duration::from_secs(r.window_secs)))
                    .collect();
                client.set_limits_bulk(bulk);
            }
            if let Some(rps) = p.requests_per_second {
                client.set_requests_per_second(rps);
            }
            if let Some(rpm) = p.requests_per_minute {
                client.set_requests_per_minute(rpm);
            }

            if p.infinite_timeout == Some(true) {
                client.set_timeout(None);
            } else if let Some(secs) = p.timeout_secs {
                client.set_timeout(Some(Duration::from_secs(secs)));
            }

            if let Some(bytes) = p.max_response_size {
                client.set_max_response_size(bytes);
            }

            #[cfg(feature = "experimental")]
            {
                if let Some(enabled) = p.offset_bypass {
                    client.set_offset_bypass(enabled);
                }
                if let Some(limit) = p.offset_limit {
                    client.set_offset_limit(limit);
                }
            }

            Ok(ok_json(&snapshot_status(client, config)))
        }
        _ => Ok(ok_json(&json!({}))),
    }
}

/// Captures a snapshot of the current client state and MCP policies respecting secret masking.
fn snapshot_status(client: &GelbooruClient, config: &McpConfig) -> Value {
    let api_key_opt = client.api_key();
    let user_id_opt = client.user_id();
    let authenticated = api_key_opt.is_some() && user_id_opt.is_some();

    let session_mgr = client.session();
    let session_label = client.get_session().and_then(|s| s.label);

    let mut val = json!({
        "base_url": client.base_url().as_str(),
        "authenticated": authenticated,
        "user_id": user_id_opt,
        "session_store_configured": session_mgr.has_store(),
        "session_exists": session_mgr.exists(),
        "session_label": session_label,
        "max_response_size": client.max_response_size(),
        "features": {
            "experimental": cfg!(feature = "experimental"),
            "download": cfg!(feature = "download"),
            "strict_schema": cfg!(feature = "strict-schema"),
        },
        "mcp_policies": {
            "allow_mutations": config.allow_mutations,
            "allow_file_io": config.allow_file_io,
            "has_allowed_dir": config.allowed_dir.is_some(),
            "expose_auth_credentials": config.expose_auth_credentials,
            "max_download_bytes": config.max_download_bytes,
        }
    });

    if let Some(key) = api_key_opt {
        if config.expose_auth_credentials {
            val["api_key"] = Value::String(key.expose_secret().to_string());
        } else {
            val["api_key_masked"] = Value::Bool(true);
        }
    }

    #[cfg(feature = "experimental")]
    {
        val["offset_bypass_enabled"] = Value::Bool(client.is_offset_bypass_enabled());
        val["offset_limit"] = Value::Number(client.offset_limit().into());
    }

    val
}
