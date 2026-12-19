//! Built-in MCP server [`GelbooruMcpServer`] on top of the official [`rmcp`] SDK.
//!
//! Implements [`rmcp::ServerHandler`], supporting both standalone execution over
//! `stdio` ([`GelbooruMcpServer::serve_stdio`]) or any async I/O pair
//! ([`GelbooruMcpServer::serve_io`]), as well as embedding Gelbooru API tools into
//! an existing host application's MCP server.
//!
//! ### Quick Start
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//!
//! # async fn example() -> gelbooru_api_rs::error::Result<()> {
//! let client = GelbooruClient::default();
//! client.mcp().serve_stdio().await?;
//! # Ok(())
//! # }
//! ```

use std::future::Future;
use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ServerHandler, ServiceExt};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};

use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::mcp::config::{McpConfig, McpServerBuilder};
use crate::mcp::tools;
use crate::state::{FileSessionStore, SessionStore};

/// Built-in MCP server for [`gelbooru_api_rs`][crate].
///
/// Wraps [`GelbooruClient`] and [`McpConfig`], providing a single entry point for
/// Model Context Protocol requests (`tools/list`, `tools/call`, `initialize`) over [`rmcp`].
#[derive(Clone)]
pub struct GelbooruMcpServer {
    /// Configured Gelbooru client for issuing API and CDN requests.
    client: GelbooruClient,
    /// Active server configuration and security policies.
    config: Arc<McpConfig>,
}

impl GelbooruMcpServer {
    /// Creates an MCP server with [`McpConfig::default()`] settings.
    ///
    /// # Arguments
    ///
    /// * `client` — [`GelbooruClient`] instance.
    pub fn new(client: GelbooruClient) -> Self {
        Self::with_config(client, McpConfig::default())
    }

    /// Creates an MCP server with an explicit [`McpConfig`].
    ///
    /// # Arguments
    ///
    /// * `client` — [`GelbooruClient`] instance.
    /// * `config` — Tool group and security policy configuration.
    pub fn with_config(client: GelbooruClient, config: McpConfig) -> Self {
        Self {
            client,
            config: Arc::new(config),
        }
    }

    /// Creates an [`McpServerBuilder`] for fine-grained server configuration.
    pub fn builder(client: GelbooruClient) -> McpServerBuilder {
        McpServerBuilder::new(client)
    }

    /// Initializes the client and server from process environment variables.
    ///
    /// Reads optional variables:
    /// - `GELBOORU_API_ENDPOINT` (or `API_GELBOORU`) — custom API URL (mirror or proxy);
    /// - `GELBOORU_SESSION_FILE` — path to a saved [`FileSessionStore`] session file;
    /// - `GELBOORU_API_KEY` and `GELBOORU_USER_ID` — auth credentials (take precedence over the session file).
    pub fn from_env() -> Self {
        let base_url = std::env::var("GELBOORU_API_ENDPOINT")
            .ok()
            .or_else(|| std::env::var("API_GELBOORU").ok())
            .filter(|s| !s.trim().is_empty());

        let mut builder = GelbooruClient::builder();
        if let Some(url) = base_url {
            builder = builder.with_base_url(url);
        }

        if let Ok(session_file) = std::env::var("GELBOORU_SESSION_FILE") {
            let trimmed = session_file.trim();
            if !trimmed.is_empty() {
                let store = FileSessionStore::new(trimmed);
                match store.load() {
                    Ok(Some(mut session)) => {
                        if let Some(raw_url) = session
                            .base_url
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let valid = url::Url::parse(raw_url)
                                .is_ok_and(|u| !u.cannot_be_a_base());
                            if !valid {
                                log::warn!(
                                    "{}",
                                    crate::tr!(
                                        "gelbooru-err-invalid-base-url",
                                        "url" => raw_url,
                                        "error" => crate::tr!("gelbooru-err-invalid-session-url")
                                    )
                                );
                                session.base_url = None;
                            }
                        }
                        builder = builder.with_session(session);
                    }
                    Ok(None) => {}
                    Err(err) => {
                        log::warn!(
                            "{}",
                            crate::tr!(
                                "gelbooru-session-load-failed",
                                "path" => trimmed,
                                "error" => err.to_string()
                            )
                        );
                    }
                }
                builder = builder.with_session_store(store);
            }
        }

        let api_key = std::env::var("GELBOORU_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let user_id = std::env::var("GELBOORU_USER_ID")
            .ok()
            .filter(|s| !s.trim().is_empty());
        if let (Some(key), Some(uid)) = (api_key, user_id) {
            builder = builder.with_auth(key, uid);
        }

        Self::new(builder.build())
    }

    /// Returns a reference to the underlying [`GelbooruClient`].
    pub fn client(&self) -> &GelbooruClient {
        &self.client
    }

    /// Returns a reference to the active [`McpConfig`].
    pub fn config(&self) -> &McpConfig {
        &self.config
    }

    /// Returns definitions of all active MCP tools accounting for enabled groups and `tool_prefix`.
    ///
    /// Convenient for composing tools across multiple servers inside a host application.
    pub fn tool_definitions(&self) -> Vec<Tool> {
        tools::collect_tools(&self.config)
    }

    /// Finds an active tool definition by its exposed name (including `tool_prefix`).
    pub fn find_tool(&self, name: &str) -> Option<Tool> {
        tools::find_tool(&self.config, name)
    }

    /// Checks whether the specified exposed tool name is handled by this server.
    pub fn handles_tool(&self, name: &str) -> bool {
        self.find_tool(name).is_some()
    }

    /// Invokes a tool directly by its exposed name and JSON arguments.
    ///
    /// Useful when embedding `gelbooru_api_rs` tools into a custom host router.
    /// Unknown or disabled tools return [`CallToolResult::error`].
    ///
    /// # Arguments
    ///
    /// * `name` — Exposed tool name (including `tool_prefix`, if configured).
    /// * `arguments` — JSON parameter object (`Value::Null` is also accepted).
    pub async fn call_tool(&self, name: &str, arguments: Value) -> CallToolResult {
        match self.dispatch_tool(name, arguments).await {
            Ok(Some(res)) => res,
            Ok(None) => tools::error_text(crate::tr!(
                "gelbooru-mcp-tool-not-found-config",
                "name" => name
            )),
            Err(err) => tools::error_text(err.to_string()),
        }
    }

    /// Runs the MCP server over standard I/O streams (`stdin` / `stdout`).
    ///
    /// Intended for local MCP clients (Claude Desktop, Cursor, VS Code, Zed, etc.).
    /// Important: when using this transport, all diagnostic logs must be directed to
    /// `stderr` so they do not corrupt JSON-RPC framing on `stdout`.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError::Mcp`] if initialization or the transport channel fails.
    pub async fn serve_stdio(&self) -> Result<()> {
        let running = self
            .clone()
            .serve(rmcp::transport::io::stdio())
            .await
            .map_err(|e| {
                GelbooruError::Mcp(crate::tr!(
                    "gelbooru-mcp-stdio-start-error",
                    "error" => e.to_string()
                ))
            })?;

        running.waiting().await.map_err(|e| {
            GelbooruError::Mcp(crate::tr!(
                "gelbooru-mcp-task-error",
                "error" => e.to_string()
            ))
        })?;
        Ok(())
    }

    /// Runs the MCP server over an arbitrary asynchronous read/write pair.
    ///
    /// Uses [`rmcp`]'s line-delimited JSON-RPC transport, suitable for sockets,
    /// named pipes, and in-memory integration tests.
    ///
    /// # Arguments
    ///
    /// * `reader` — Input asynchronous stream ([`AsyncRead`]).
    /// * `writer` — Output asynchronous stream ([`AsyncWrite`]).
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError::Mcp`] if initialization or the transport channel fails.
    pub async fn serve_io<R, W>(&self, reader: R, writer: W) -> Result<()>
    where
        R: AsyncRead + Send + Unpin + 'static,
        W: AsyncWrite + Send + Unpin + 'static,
    {
        let running = self
            .clone()
            .serve((reader, writer))
            .await
            .map_err(|e| {
                GelbooruError::Mcp(crate::tr!(
                    "gelbooru-mcp-io-start-error",
                    "error" => e.to_string()
                ))
            })?;

        running.waiting().await.map_err(|e| {
            GelbooruError::Mcp(crate::tr!(
                "gelbooru-mcp-task-error",
                "error" => e.to_string()
            ))
        })?;
        Ok(())
    }

    /// Internal tool call routing after stripping `tool_prefix`.
    async fn dispatch_tool(
        &self,
        exposed_name: &str,
        arguments: Value,
    ) -> Result<Option<CallToolResult>> {
        let Some(raw_name) = self.config.strip_prefix(exposed_name) else {
            return Ok(None);
        };

        log::debug!(
            "{}",
            crate::tr!(
                "gelbooru-mcp-dispatch-call",
                "exposed" => exposed_name,
                "raw" => raw_name
            )
        );
        match tools::dispatch(&self.client, &self.config, raw_name, arguments).await {
            Some(res) => res.map(Some),
            None => Ok(None),
        }
    }

    /// Returns the set of all active tool names (used for registry validation).
    #[cfg(test)]
    pub(crate) fn tool_names_set(&self) -> std::collections::HashSet<String> {
        self.tool_definitions()
            .into_iter()
            .map(|t| t.name.into_owned())
            .collect()
    }
}

impl ServerHandler for GelbooruMcpServer {
    /// Returns server metadata and capabilities for the `initialize` handshake.
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                self.config.server_name.clone(),
                self.config.server_version.clone(),
            ));

        if let Some(instructions) = &self.config.instructions {
            info = info.with_instructions(instructions.clone());
        }

        info
    }

    /// Returns the list of available tools for `tools/list`.
    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = std::result::Result<ListToolsResult, ErrorData>> + Send + '_ {
        let tools = self.tool_definitions();
        std::future::ready(Ok(ListToolsResult::with_all_items(tools)))
    }

    /// Returns a tool definition by name for internal [`rmcp`] validation.
    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.find_tool(name)
    }

    /// Handles a `tools/call` request from the MCP client.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> std::result::Result<CallToolResponse, ErrorData> {
        let name = request.name.into_owned();
        let args = request
            .arguments
            .map(Value::Object)
            .unwrap_or_else(|| json!({}));

        match self.dispatch_tool(&name, args).await {
            Ok(Some(result)) => Ok(CallToolResponse::Complete(result)),
            Ok(None) => Err(ErrorData::invalid_params(
                crate::tr!("gelbooru-mcp-tool-not-found", "name" => name),
                None,
            )),
            Err(err) => Ok(CallToolResponse::Complete(tools::error_text(
                err.to_string(),
            ))),
        }
    }
}

// =========================================================================
// 🧪 UNIT TESTS FOR MCP CONFIGURATION, SCHEMAS, AND TRANSPORT
// =========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::enums::{Rating, SortField, SortOrder, TagSortField};
    use crate::api::filters::Comparison;
    use crate::mcp::config::McpToolGroup;
    use std::collections::HashSet;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    /// Verifies completeness, name uniqueness, annotations, and JSON schema validity of all tools.
    #[test]
    fn test_mcp_tool_definitions_valid_and_unique() {
        let server = GelbooruClient::default().mcp();
        let defs = server.tool_definitions();

        #[cfg(not(feature = "experimental"))]
        assert_eq!(defs.len(), 7);
        #[cfg(feature = "experimental")]
        assert_eq!(defs.len(), 8);

        let names: HashSet<String> = defs.iter().map(|t| t.name.to_string()).collect();
        assert_eq!(names.len(), defs.len(), "Tool names must be unique");

        for tool in &defs {
            assert!(
                tool.description
                    .as_deref()
                    .is_some_and(|d| !d.trim().is_empty()),
                "Tool {} must have a description",
                tool.name
            );
            assert!(
                tool.annotations.is_some(),
                "Tool {} must have ToolAnnotations",
                tool.name
            );
            let schema_val = tool.schema_as_json_value();
            assert_eq!(
                schema_val["type"], "object",
                "Schema for tool {} must have type='object'",
                tool.name
            );
        }

        // Verify enum values match static VARIANTS constants
        let posts_tool = server.find_tool("posts_search").unwrap();
        let posts_schema = posts_tool.schema_as_json_value();
        assert_eq!(
            posts_schema["properties"]["rating"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            Rating::VARIANTS.len()
        );
        assert_eq!(
            posts_schema["properties"]["exclude_rating"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            Rating::VARIANTS.len()
        );
        assert_eq!(
            posts_schema["properties"]["sort_field"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            SortField::VARIANTS.len()
        );
        assert_eq!(
            posts_schema["properties"]["sort_order"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            SortOrder::VARIANTS.len()
        );
        assert_eq!(
            posts_schema["properties"]["filters"]["items"]["properties"]["comparison"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            Comparison::VARIANTS.len()
        );

        let tags_tool = server.find_tool("tags_search").unwrap();
        let tags_schema = tags_tool.schema_as_json_value();
        assert_eq!(
            tags_schema["properties"]["order"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            SortOrder::VARIANTS.len()
        );
        assert_eq!(
            tags_schema["properties"]["orderby"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            TagSortField::VARIANTS.len()
        );

        let dl_tool = server.find_tool("posts_download").unwrap();
        let dl_schema = dl_tool.schema_as_json_value();
        let dl_actions = dl_schema["properties"]["action"]["enum"]
            .as_array()
            .unwrap();
        #[cfg(feature = "download")]
        assert!(dl_actions.iter().any(|v| v.as_str() == Some("save_post")));
        #[cfg(not(feature = "download"))]
        assert!(!dl_actions.iter().any(|v| v.as_str() == Some("save_post")));
    }

    /// Verifies tool name prefixing and domain group filtering.
    #[test]
    fn test_mcp_prefix_and_group_filtering() {
        let server = GelbooruClient::default()
            .mcp_builder()
            .with_tool_prefix("gb_")
            .public_only()
            .build();

        let names = server.tool_names_set();
        assert!(names.contains("gb_posts_search"));
        assert!(names.contains("gb_posts_get"));
        assert!(names.contains("gb_tags_search"));
        assert!(names.contains("gb_tags_autocomplete"));
        assert!(names.contains("gb_posts_download"));
        #[cfg(feature = "experimental")]
        assert!(names.contains("gb_posts_paginate"));
        assert!(!names.contains("gb_client_status"));
        assert!(!names.contains("gb_client_configure"));
        assert!(!names.contains("posts_search"));

        assert!(server.handles_tool("gb_posts_search"));
        assert!(!server.handles_tool("posts_search"));
        assert!(!server.handles_tool("gb_client_status"));
        assert!(!server.config().is_group_enabled(McpToolGroup::Client));
    }

    /// Verifies enforcement of security policies (`allow_mutations`, `allow_file_io`, `allowed_dir`, `expose_auth_credentials`).
    #[tokio::test]
    async fn test_mcp_security_policies_enforced() {
        let client = GelbooruClient::builder()
            .with_auth("super_secret_api_key", "424242")
            .build();

        // 1. Default api_key masking
        let default_server = client.mcp();
        let status_res = default_server.call_tool("client_status", json!({})).await;
        assert_ne!(status_res.is_error, Some(true));
        let status_text = &status_res.content[0].as_text().unwrap().text;
        let status_json: Value = serde_json::from_str(status_text).unwrap();
        assert_eq!(status_json["authenticated"], true);
        assert_eq!(status_json["api_key_masked"], true);
        assert!(status_json.get("api_key").is_none());
        assert!(!status_text.contains("super_secret_api_key"));

        // 2. Deny client configuration mutations
        let readonly_server = client.mcp_builder().allow_mutations(false).build();
        let mut_res = readonly_server
            .call_tool("client_configure", json!({ "requests_per_second": 3 }))
            .await;
        assert_eq!(mut_res.is_error, Some(true));
        assert!(
            mut_res.content[0]
                .as_text()
                .unwrap()
                .text
                .contains("allow_mutations = false")
        );

        // 3. Check resolve_file_path: deny file IO by default and prevent path traversal
        let err_io = crate::mcp::tools::resolve_file_path(
            default_server.config(),
            "test.jpg",
            "posts_download(save_file)",
        )
        .unwrap_err();
        assert!(err_io.to_string().contains("allow_file_io = false"));

        let sandbox_dir = std::env::temp_dir().join("gelbooru_mcp_sandbox_test");
        std::fs::create_dir_all(&sandbox_dir).unwrap();
        let sandbox_server = client.mcp_builder().with_allowed_dir(&sandbox_dir).build();

        let escape_err = crate::mcp::tools::resolve_file_path(
            sandbox_server.config(),
            "../escape.jpg",
            "posts_download(save_file)",
        )
        .unwrap_err();
        assert!(escape_err.to_string().contains(".."));

        let _ = std::fs::remove_dir_all(&sandbox_dir);
    }

    /// Verifies the full JSON-RPC handshake and tool call cycle via `serve_io` over `tokio::io::duplex`.
    #[tokio::test]
    async fn test_mcp_wire_handshake_and_tools_list() {
        let server = GelbooruClient::default()
            .mcp_builder()
            .with_server_info("gelbooru-test", "0.7.0-test")
            .with_tool_prefix("gb_")
            .build();

        let (client_read, server_write) = tokio::io::duplex(64 * 1024);
        let (server_read, mut client_write) = tokio::io::duplex(64 * 1024);

        let handle = tokio::spawn(async move { server.serve_io(server_read, server_write).await });

        let mut reader = BufReader::new(client_read).lines();

        // 1. initialize
        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "test-client", "version": "1.0" }
            }
        });
        client_write
            .write_all(format!("{init_req}\n").as_bytes())
            .await
            .unwrap();
        client_write.flush().await.unwrap();

        let init_line = reader.next_line().await.unwrap().unwrap();
        let init_resp: Value = serde_json::from_str(&init_line).unwrap();
        assert_eq!(init_resp["id"], 1);
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "gelbooru-test");
        assert_eq!(
            init_resp["result"]["serverInfo"]["version"],
            "0.7.0-test"
        );
        assert!(init_resp["result"]["capabilities"]["tools"].is_object());

        // 2. notifications/initialized
        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        client_write
            .write_all(format!("{notif}\n").as_bytes())
            .await
            .unwrap();
        client_write.flush().await.unwrap();

        // 3. tools/list
        let list_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        });
        client_write
            .write_all(format!("{list_req}\n").as_bytes())
            .await
            .unwrap();
        client_write.flush().await.unwrap();

        let list_line = reader.next_line().await.unwrap().unwrap();
        let list_resp: Value = serde_json::from_str(&list_line).unwrap();
        assert_eq!(list_resp["id"], 2);
        let tools_arr = list_resp["result"]["tools"].as_array().unwrap();
        assert!(
            tools_arr
                .iter()
                .any(|t| t["name"].as_str() == Some("gb_posts_search"))
        );

        // 4. Unknown tool returns a JSON-RPC error (-32602)
        let bad_call = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "non_existent_tool",
                "arguments": {}
            }
        });
        client_write
            .write_all(format!("{bad_call}\n").as_bytes())
            .await
            .unwrap();
        client_write.flush().await.unwrap();

        let bad_line = reader.next_line().await.unwrap().unwrap();
        let bad_resp: Value = serde_json::from_str(&bad_line).unwrap();
        assert_eq!(bad_resp["id"], 3);
        assert!(bad_resp["error"].is_object());

        drop(client_write);
        let serve_res = handle.await.unwrap();
        assert!(serve_res.is_ok(), "serve_io failed with error: {serve_res:?}");
    }

    /// Live network smoke test of public MCP tools against the real Gelbooru API.
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_mcp_public_smoke_ok() {
        let client = crate::test_common::setup_client(true).await;
        let server = client.mcp();

        let post = server
            .call_tool("posts_get", json!({ "id": 12_582_330 }))
            .await;
        assert_ne!(post.is_error, Some(true));
        let post_json: Value =
            serde_json::from_str(&post.content[0].as_text().unwrap().text).unwrap();
        assert_eq!(post_json["id"], 12_582_330);

        let suggestions = server
            .call_tool(
                "tags_autocomplete",
                json!({ "term": "1girl", "limit": 3 }),
            )
            .await;
        assert_ne!(suggestions.is_error, Some(true));
    }
}
