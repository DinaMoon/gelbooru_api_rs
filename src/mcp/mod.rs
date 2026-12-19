//! Built-in MCP (Model Context Protocol) server for [`gelbooru_api_rs`][crate].
//!
//! Available when the `mcp` compilation feature is enabled (enabled by default), built
//! on top of the official [`rmcp`] Rust SDK. Allows launching a standalone `stdio`
//! MCP server immediately or embedding Gelbooru API tools into an existing host application's MCP router.
//!
//! ### Quick Start
//!
//! **1. Standalone `stdio` MCP server:**
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//!
//! #[tokio::main]
//! async fn main() -> gelbooru_api_rs::error::Result<()> {
//!     let client = GelbooruClient::default();
//!     client.mcp().serve_stdio().await
//! }
//! ```
//!
//! **2. Fine-grained configuration and prefix composition:**
//! ```rust
//! use gelbooru_api_rs::GelbooruClient;
//!
//! let client = GelbooruClient::default();
//! let server = client
//!     .mcp_builder()
//!     .with_tool_prefix("gelbooru_")
//!     .public_only()
//!     .allow_mutations(false)
//!     .build();
//!
//! assert!(server.handles_tool("gelbooru_posts_search"));
//! assert!(!server.handles_tool("gelbooru_client_status"));
//! ```

pub mod config;
pub mod server;
pub mod tools;

pub use config::{McpConfig, McpServerBuilder, McpToolGroup};
pub use server::GelbooruMcpServer;

/// Re-export of core MCP protocol models from [`rmcp::model`].
pub use rmcp::model::{
    CallToolResult, ContentBlock, ErrorData, Implementation, ServerConfig, Tool, ToolAnnotations,
};
