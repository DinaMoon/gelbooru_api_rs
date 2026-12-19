//! Configuration, tool groups, and builder for the built-in Gelbooru MCP server.
//!
//! Combines server identity metadata ([`McpConfig`]), domain tool group filtering
//! ([`McpToolGroup`]), and security policies governing client configuration mutations,
//! filesystem I/O, download size limits, and credential exposure (`api_key` / `user_id`).
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::mcp::McpToolGroup;
//!
//! let client = GelbooruClient::default();
//! let server = client
//!     .mcp_builder()
//!     .with_tool_prefix("gelbooru_")
//!     .public_only()
//!     .allow_mutations(false)
//!     .build();
//!
//! assert!(server.config().is_group_enabled(McpToolGroup::Posts));
//! assert!(!server.config().is_group_enabled(McpToolGroup::Client));
//! ```

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::client::GelbooruClient;
use crate::mcp::server::GelbooruMcpServer;

/// Default maximum media file size returned as `base64` (10 MiB).
pub const DEFAULT_MAX_DOWNLOAD_BYTES: usize = 10 * 1024 * 1024;

/// Domain group of tools exposed by the built-in MCP server.
///
/// Allows a host application to restrict tool visibility — for example, exposing only
/// read-only post, tag, and media tools without client management controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum McpToolGroup {
    /// Post search and retrieval tools (`posts_search`, `posts_get`).
    Posts,
    /// Tag metadata search and autocomplete tools (`tags_search`, `tags_autocomplete`).
    Tags,
    /// Post media downloading and saving (`posts_download`).
    Media,
    /// Client status diagnostics and runtime configuration (`client_status`, `client_configure`).
    Client,
    /// Experimental deep pagination tools (`posts_paginate`, `experimental` feature).
    #[cfg(feature = "experimental")]
    Experimental,
}

impl McpToolGroup {
    /// Returns the full set of tool groups available under the current feature flags.
    pub fn all() -> BTreeSet<Self> {
        let mut set = Self::public();
        set.insert(Self::Client);
        set
    }

    /// Returns the set of public content tool groups (excluding client management).
    pub fn public() -> BTreeSet<Self> {
        let items: &[Self] = &[
            Self::Posts,
            Self::Tags,
            Self::Media,
            #[cfg(feature = "experimental")]
            Self::Experimental,
        ];
        items.iter().copied().collect()
    }
}

/// Configuration for the built-in [`GelbooruMcpServer`].
///
/// Defines protocol metadata, an optional tool name prefix for safe embedding into a
/// host server, enabled tool groups, and security policies.
#[derive(Debug, Clone)]
pub struct McpConfig {
    /// MCP server name reported in `initialize` (`serverInfo.name`).
    pub server_name: String,
    /// MCP server version reported in `initialize` (`serverInfo.version`).
    pub server_version: String,
    /// Human-readable server instructions sent to the LLM client.
    pub instructions: Option<String>,
    /// Optional prefix prepended to all tool names (e.g., `"gelbooru_"`).
    pub tool_prefix: Option<String>,
    /// Set of enabled domain tool groups.
    pub enabled_groups: BTreeSet<McpToolGroup>,
    /// Whether mutating client configuration operations (`client_configure`) are permitted.
    pub allow_mutations: bool,
    /// Whether writing media files to the local filesystem (`save_file`, `save_post`) is permitted.
    pub allow_file_io: bool,
    /// Optional base directory sandboxing file operations when `allow_file_io` is enabled.
    pub allowed_dir: Option<PathBuf>,
    /// Whether returning the unmasked `api_key` in `client_status` / `client_configure` is permitted.
    pub expose_auth_credentials: bool,
    /// Maximum file size in bytes allowed for `download_base64` (`None` = unlimited).
    pub max_download_bytes: Option<usize>,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            server_name: "gelbooru_api_rs".to_string(),
            server_version: env!("CARGO_PKG_VERSION").to_string(),
            instructions: Some(crate::tr!("gelbooru-mcp-instructions")),
            tool_prefix: None,
            enabled_groups: McpToolGroup::all(),
            allow_mutations: true,
            allow_file_io: false,
            allowed_dir: None,
            expose_auth_credentials: false,
            max_download_bytes: Some(DEFAULT_MAX_DOWNLOAD_BYTES),
        }
    }
}

impl McpConfig {
    /// Creates a configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a configuration exposing only public tool groups with mutations disabled.
    pub fn public_only() -> Self {
        Self {
            enabled_groups: McpToolGroup::public(),
            allow_mutations: false,
            ..Self::default()
        }
    }

    /// Checks whether the given tool group is enabled.
    pub fn is_group_enabled(&self, group: McpToolGroup) -> bool {
        self.enabled_groups.contains(&group)
    }

    /// Builds the public tool name applying `tool_prefix`.
    pub fn prefixed_name(&self, raw_name: &str) -> String {
        match &self.tool_prefix {
            Some(prefix) if !prefix.is_empty() => format!("{prefix}{raw_name}"),
            _ => raw_name.to_string(),
        }
    }

    /// Strips `tool_prefix` (if configured) to extract the base tool name.
    pub fn strip_prefix<'a>(&self, exposed_name: &'a str) -> Option<&'a str> {
        match &self.tool_prefix {
            Some(prefix) if !prefix.is_empty() => exposed_name.strip_prefix(prefix.as_str()),
            _ => Some(exposed_name),
        }
    }
}

/// Step-by-step builder for [`GelbooruMcpServer`].
#[derive(Clone)]
pub struct McpServerBuilder {
    /// Gelbooru client backing the server.
    client: GelbooruClient,
    /// Accumulated MCP server configuration.
    config: McpConfig,
}

impl McpServerBuilder {
    /// Creates a builder for the specified [`GelbooruClient`].
    ///
    /// # Arguments
    ///
    /// * `client` — Preconfigured [`GelbooruClient`] instance.
    pub fn new(client: GelbooruClient) -> Self {
        Self {
            client,
            config: McpConfig::default(),
        }
    }

    /// Replaces the entire server configuration with the provided [`McpConfig`].
    pub fn with_config(mut self, config: McpConfig) -> Self {
        self.config = config;
        self
    }

    /// Sets the server name and version reported in `initialize`.
    pub fn with_server_info(
        mut self,
        name: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        self.config.server_name = name.into();
        self.config.server_version = version.into();
        self
    }

    /// Sets or clears server instructions for the LLM client.
    pub fn with_instructions(mut self, instructions: impl Into<Option<String>>) -> Self {
        self.config.instructions = instructions.into();
        self
    }

    /// Sets a prefix prepended to all exported tool names.
    pub fn with_tool_prefix(mut self, prefix: impl Into<String>) -> Self {
        let prefix = prefix.into();
        self.config.tool_prefix = if prefix.is_empty() {
            None
        } else {
            Some(prefix)
        };
        self
    }

    /// Replaces the set of enabled [`McpToolGroup`] groups.
    pub fn with_groups<I>(mut self, groups: I) -> Self
    where
        I: IntoIterator<Item = McpToolGroup>,
    {
        self.config.enabled_groups = groups.into_iter().collect();
        self
    }

    /// Enables a single domain tool group.
    pub fn enable_group(mut self, group: McpToolGroup) -> Self {
        self.config.enabled_groups.insert(group);
        self
    }

    /// Disables a single domain tool group.
    pub fn disable_group(mut self, group: McpToolGroup) -> Self {
        self.config.enabled_groups.remove(&group);
        self
    }

    /// Keeps only public content tool groups (disables `Client`).
    pub fn public_only(mut self) -> Self {
        self.config.enabled_groups = McpToolGroup::public();
        self
    }

    /// Allows or denies mutating client configuration operations (`client_configure`).
    pub fn allow_mutations(mut self, allow: bool) -> Self {
        self.config.allow_mutations = allow;
        self
    }

    /// Allows or denies writing media files to disk (`save_file`, `save_post`).
    pub fn allow_file_io(mut self, allow: bool) -> Self {
        self.config.allow_file_io = allow;
        self
    }

    /// Restricts file operations to the given directory and automatically enables `allow_file_io`.
    pub fn with_allowed_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.config.allowed_dir = Some(dir.into());
        self.config.allow_file_io = true;
        self
    }

    /// Allows or denies returning the raw `api_key` in client status tool responses.
    pub fn expose_auth_credentials(mut self, expose: bool) -> Self {
        self.config.expose_auth_credentials = expose;
        self
    }

    /// Sets the maximum file size in bytes allowed for `download_base64`.
    pub fn with_max_download_bytes(mut self, limit: Option<usize>) -> Self {
        self.config.max_download_bytes = limit;
        self
    }

    /// Builds the configured [`GelbooruMcpServer`].
    pub fn build(self) -> GelbooruMcpServer {
        GelbooruMcpServer::with_config(self.client, self.config)
    }
}
