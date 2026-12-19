//! # 🎨 gelbooru_api_rs
//!
//! A high-performance, type-safe, and resilient asynchronous Rust SDK for the [Gelbooru](https://gelbooru.com) platform API.
//!
//! Built on the modern Rust stack (edition 2024) on top of the modular [`moonclient`] networking core,
//! providing full coverage of posts, tags, autocomplete, and streaming file download endpoints.
//!
//! **Official platform documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ---
//!
//! ### 🚀 Key Architectural Features
//!
//! - **Hierarchical Route Tree:** the call structure mirrors the API layout:
//!   - Posts and cursor pagination: [`client.api().posts()`][crate::api::ApiRoutes::posts];
//!   - Tag metadata lookup and autocomplete: [`client.api().tags()`][crate::api::ApiRoutes::tags].
//! - **Multi-Level Rate Limiting and Retries:** built-in ban protection (5 RPS / 90 RPM by default)
//!   and automatic retries with exponential backoff via the [`moonclient`] core.
//! - **Cryptographic Hygiene:** protects the personal `api_key` in memory via [`SecretString`][secrecy::SecretString],
//!   preventing secrets from leaking into logs or stack traces.
//! - **100% JSON & XML Fidelity:** bidirectional serialization of the [`GelbooruResponse`][crate::models::common::GelbooruResponse]
//!   container and [`Post`][crate::models::post::Post] model preserving original timestamp offsets ([`FixedOffset`][chrono::FixedOffset]),
//!   string flags, and formatted XML export via [`GelbooruResponse::to_xml`][crate::models::common::GelbooruResponse::to_xml].
//! - **Experimental Offset Wall Bypass (`experimental`, enabled by default):**
//!   transparent `pid` reset via an ID cursor (`id:<` / `id:>` / `id:<=` / `id:>=`) in [`PostsRoutes::get_list`][crate::api::posts::PostsRoutes::get_list]
#![cfg_attr(
    feature = "experimental",
    doc = "  and sequential [`PostPaginator`][crate::api::posts::PostPaginator] to overcome Gelbooru's limit (`Too deep` when `offset > 1_000`)."
)]
#![cfg_attr(
    not(feature = "experimental"),
    doc = "  and sequential `PostPaginator` to overcome Gelbooru's limit (`Too deep` when `offset > 1_000`)."
)]
//! - **Strict Schema Auditing (`strict-schema`):** disables `Other(String)` fallback variants in extensible enums
//!   ([`Rating`][crate::api::enums::Rating], [`PostStatus`][crate::api::enums::PostStatus]) for early detection of backend changes in tests.
//! - **Built-in Localization (i18n):** dynamic interpolation of logs, error messages, and MCP tool descriptions
//!   in the user's preferred language via Project Fluent (`en-US` and `ru-RU` bundles, falling back to `en`).
#![cfg_attr(
    feature = "mcp",
    doc = "- **Built-in MCP Server (`mcp` feature, enabled by default):** ready-to-use Model Context Protocol server powered by the official [`rmcp`] SDK (`client.mcp()` / `client.mcp_builder()`), covering the entire Gelbooru API with configurable security policies and easy embedding into an existing host application server."
)]
#![cfg_attr(
    not(feature = "mcp"),
    doc = "- **Built-in MCP Server (`mcp` feature, enabled by default):** ready-to-use Model Context Protocol server powered by the official `rmcp` SDK (`client.mcp()` / `client.mcp_builder()`), covering the entire Gelbooru API with configurable security policies and easy embedding into an existing host application server."
)]
//!
//! ---
//!
//! ### 🎛️ Feature Flags
//!
//! - `default = ["experimental", "mcp"]` — enables experimental ID-cursor offset wall bypass and the built-in MCP server by default;
#![cfg_attr(
    feature = "mcp",
    doc = "- `mcp` *(enabled by default)* — enables the [`mcp`] module with the built-in [`GelbooruMcpServer`] on top of [`rmcp`];"
)]
#![cfg_attr(
    not(feature = "mcp"),
    doc = "- `mcp` *(enabled by default)* — enables the `mcp` module with the built-in `GelbooruMcpServer` on top of `rmcp`;"
)]
#![cfg_attr(
    feature = "experimental",
    doc = "- `experimental` — enables cursor navigation methods ([`PostFilters::with_id_cursor`][crate::api::filters::PostFilters::with_id_cursor], [`PostFilters::with_id_less_than`][crate::api::filters::PostFilters::with_id_less_than], [`PostPaginator`][crate::api::posts::PostPaginator]) and automatic offset reset in [`PostsRoutes::get_list`][crate::api::posts::PostsRoutes::get_list];"
)]
#![cfg_attr(
    not(feature = "experimental"),
    doc = "- `experimental` — enables cursor navigation methods (`with_id_cursor`, `with_id_less_than`, `PostPaginator`) and automatic offset reset in [`PostsRoutes::get_list`][crate::api::posts::PostsRoutes::get_list];"
)]
#![cfg_attr(
    feature = "download",
    doc = "- `download` — enables the streaming media [`Downloader`][crate::download::Downloader] module with atomic `.bak` writes and progress callbacks;"
)]
#![cfg_attr(
    not(feature = "download"),
    doc = "- `download` — enables the streaming media `download::Downloader` module with atomic `.bak` writes and progress callbacks;"
)]
//! - `strict-schema` — disables `Other(String)` in [`Rating`][crate::api::enums::Rating] and [`PostStatus`][crate::api::enums::PostStatus] for strict API schema auditing;
//! - `mutating-tests` — allows executing mutating operations in live `fetch_` tests (unified standard with `shikimori_api`).
//!
//! ---
//!
//! ### 📦 Quick Start
//!
//! Add the dependency to your `Cargo.toml`:
//!
//! ```toml
//! [dependencies]
//! gelbooru_api_rs = "0.7.0"
//! tokio = { version = "1", features = ["full"] }
//! ```
//!
//! #### 1. Searching Posts with Advanced Filtering
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::api::enums::{Rating, SortField, SortOrder};
//! use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};
//!
//! #[tokio::main]
//! async fn main() -> gelbooru_api_rs::Result<()> {
//!     let client = GelbooruClient::default();
//!
//!     let filters = PostFilters::new()
//!         .with_tags(&["landscape", "clouds"])
//!         .with_filter(SearchTag::exclude("blue_sky"))
//!         .with_filter(SearchTag::rating(Rating::General))
//!         .with_filter(SearchTag::width(Comparison::GreaterOrEqual, 1920))
//!         .with_filter(SearchTag::sort(SortField::Score, SortOrder::Desc))
//!         .with_limit(5);
//!
//!     let response = client.api().posts().get_list(filters).await?;
//!     for post in response.data {
//!         println!("ID: {} | {}x{} | {}", post.id, post.width, post.height, post.file_url);
//!     }
//!
//!     Ok(())
//! }
//! ```
//!
//! #### 2. Searching Tags and Autocomplete
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
//! use gelbooru_api_rs::api::filters::TagFilters;
//!
//! #[tokio::main]
//! async fn main() -> gelbooru_api_rs::Result<()> {
//!     let client = GelbooruClient::default();
//!
//!     let tag_filters = TagFilters::new()
//!         .with_name_pattern("rust%")
//!         .with_sorting(TagSortField::Count)
//!         .with_order(SortOrder::Desc)
//!         .with_limit(5);
//!
//!     let tags = client.api().tags().get_list(tag_filters).await?;
//!     for tag in tags.data {
//!         println!("Tag: {} ({})", tag.name, tag.count);
//!     }
//!
//!     let suggestions = client.api().tags().autocomplete("1girl", 5).await?;
//!     println!("Suggestions: {}", suggestions.len());
//!     Ok(())
//! }
//! ```
//!
//! ---
//!
//! ### 🗺️ Module Structure
//!
//! - [`api`]: Endpoint request routers ([`posts`][crate::api::posts], [`tags`][crate::api::tags]), enums [`enums`][crate::api::enums], and filters [`filters`][crate::api::filters];
//! - [`client`]: Main client [`GelbooruClient`], builder [`GelbooruClientBuilder`], session manager [`SessionManager`], and gateway [`HttpGateway`][crate::client::HttpGateway];
#![cfg_attr(
    feature = "mcp",
    doc = "- [`mcp`]: *(feature `mcp`)* Built-in MCP server [`GelbooruMcpServer`], configuration [`McpConfig`], and builder [`McpServerBuilder`];"
)]
#![cfg_attr(
    not(feature = "mcp"),
    doc = "- `mcp`: *(feature `mcp`)* Built-in MCP server `GelbooruMcpServer`, configuration `McpConfig`, and builder `McpServerBuilder`;"
)]
//! - [`models`]: Typed data models ([`Post`][crate::models::post::Post], [`Tag`][crate::models::tag::Tag], [`GelbooruResponse`][crate::models::common::GelbooruResponse]);
//! - [`error`]: Centralized [`GelbooruError`] enum and [`Result`] alias;
//! - [`hooks`]: Request lifecycle interceptor [`GelbooruHook`][crate::hooks::GelbooruHook];
//! - [`state`]: Authentication state, session models ([`Session`], [`SessionStore`], [`FileSessionStore`]), and client settings [`GelbooruState`][crate::state::GelbooruState].

#![allow(rustdoc::private_intra_doc_links)]

/// Application-level request routing for the Gelbooru API (posts, tags, enums, and filters).
pub mod api;
/// Main library client ([`GelbooruClient`]), builder ([`GelbooruClientBuilder`]), and HTTP gateway.
pub mod client;
/// Streaming asynchronous media download module (enabled via the `download` feature).
#[cfg(feature = "download")]
pub mod download;
/// Error models and specialized [`Result`] type alias.
pub mod error;
/// Network request lifecycle hooks and auth-key injection plugin.
pub mod hooks;
/// Built-in MCP (Model Context Protocol) server for `gelbooru_api_rs` (enabled via the `mcp` feature).
#[cfg(feature = "mcp")]
pub mod mcp;
/// Strongly typed data models for posts, tags, and generic response containers.
pub mod models;
/// Internal client state model, authentication credentials, and offset-bypass settings.
pub mod state;

use std::sync::Once;

// =========================================================================
// NETWORK TRANSPORT RE-EXPORTS FROM MOONCLIENT CORE
// =========================================================================

/// Re-export of the low-level asynchronous HTTP client [`reqwest`].
pub use moonclient::reqwest;
/// Re-export of the [`reqwest_middleware`] middleware layer.
pub use moonclient::reqwest_middleware;
/// Re-export of the [`reqwest_tracing`] network request tracing and logging layer.
pub use moonclient::reqwest_tracing;

/// Internal synchronization primitive ensuring strictly one-time registration of localization dictionaries.
static INIT_I18N: Once = Once::new();

/// Initializes compiled Gelbooru internationalization (i18n) dictionaries in the shared `moonclient` registry.
///
/// Registers both English (`en-US`) and Russian (`ru-RU`) localization bundles.
/// Guarantees thread-safe, one-time registration on first call via [`std::sync::Once`].
///
/// Called automatically when the first [`GelbooruClient`] instance is created and on any lookup
/// of localized messages, but can also be invoked manually in test environments or utilities.
///
/// # Example
///
/// ```rust
/// gelbooru_api_rs::init_gelbooru_i18n();
/// ```
pub fn init_gelbooru_i18n() {
    INIT_I18N.call_once(|| {
        // Register core Gelbooru dictionaries for the Russian locale
        moonclient::i18n::register_resource(
            "ru-RU",
            concat!(
                include_str!("../locales/ru-RU/client.ftl"),
                "\n",
                include_str!("../locales/ru-RU/models.ftl"),
                "\n",
                include_str!("../locales/ru-RU/errors.ftl"),
            ),
        );

        // Register core Gelbooru dictionaries for the English locale
        moonclient::i18n::register_resource(
            "en-US",
            concat!(
                include_str!("../locales/en-US/client.ftl"),
                "\n",
                include_str!("../locales/en-US/models.ftl"),
                "\n",
                include_str!("../locales/en-US/errors.ftl"),
            ),
        );

        // Register built-in MCP server dictionaries when the `mcp` feature is active
        #[cfg(feature = "mcp")]
        {
            moonclient::i18n::register_resource(
                "ru-RU",
                include_str!("../locales/ru-RU/mcp.ftl"),
            );
            moonclient::i18n::register_resource(
                "en-US",
                include_str!("../locales/en-US/mcp.ftl"),
            );
        }
    });
}

/// Internal translation macro ensuring `gelbooru_api_rs` dictionaries are registered beforehand.
macro_rules! tr {
    ($($arg:tt)*) => {{
        $crate::init_gelbooru_i18n();
        moonclient::tr!($($arg)*)
    }};
}

pub(crate) use tr;

// =========================================================================
// IntoSegment TRAIT IMPLEMENTATIONS FOR GELBOORU DOMAIN TYPES
// =========================================================================

/// Re-export of the trait for safely converting types into URL path segments from `moonclient`.
pub use moonclient::IntoSegment;

// =========================================================================
// PUBLIC RE-EXPORTS FOR END USERS
// =========================================================================

/// Re-export of the generic safe URL builder macro from `moonclient`.
pub use moonclient::build_url;

/// Main application client, builder, and session manager for interacting with the Booru API.
pub use client::{GelbooruClient, GelbooruClientBuilder, SessionManager};
/// Session models and persistent credential storage abstractions.
pub use state::{FileSessionStore, Session, SessionStore};
/// Primary error enum and specialized [`Result`] type alias.
pub use error::{GelbooruError, Result};

/// Re-export of the official Rust SDK for the Model Context Protocol ([`rmcp`]).
#[cfg(feature = "mcp")]
pub use rmcp;

/// Public facade for the built-in MCP server, its configuration, and tool grouping.
#[cfg(feature = "mcp")]
pub use mcp::{GelbooruMcpServer, McpConfig, McpServerBuilder, McpToolGroup};

#[cfg(test)]
extern crate self as gelbooru_api_rs;

#[cfg(test)]
#[path = "../tests/common.rs"]
pub mod test_common;

#[cfg(test)]
mod i18n_tests {
    use crate::error::GelbooruError;
    use crate::models::post::Post;
    use moonclient::i18n::{FluentArgs, TASK_LOCALE, translate};
    use std::collections::BTreeSet;

    /// Extracts message key names from raw FTL dictionary source text.
    fn extract_ftl_keys(source: &str) -> BTreeSet<String> {
        source
            .lines()
            .filter_map(|line| {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    return None;
                }
                let (key, _) = trimmed.split_once('=')?;
                let key = key.trim();
                if key.is_empty() || key.starts_with('.') {
                    return None;
                }
                Some(key.to_string())
            })
            .collect()
    }

    /// Verifies symmetry of all keys between `ru-RU` and `en-US` and their resolution in both locales.
    #[tokio::test]
    async fn unit_i18n_all_ftl_keys_registered_and_symmetric() {
        crate::init_gelbooru_i18n();

        let ru_base = concat!(
            include_str!("../locales/ru-RU/client.ftl"),
            "\n",
            include_str!("../locales/ru-RU/models.ftl"),
            "\n",
            include_str!("../locales/ru-RU/errors.ftl"),
        );
        let en_base = concat!(
            include_str!("../locales/en-US/client.ftl"),
            "\n",
            include_str!("../locales/en-US/models.ftl"),
            "\n",
            include_str!("../locales/en-US/errors.ftl"),
        );

        #[allow(unused_mut)]
        let mut ru_keys = extract_ftl_keys(ru_base);
        #[allow(unused_mut)]
        let mut en_keys = extract_ftl_keys(en_base);

        #[cfg(feature = "mcp")]
        {
            ru_keys.extend(extract_ftl_keys(include_str!("../locales/ru-RU/mcp.ftl")));
            en_keys.extend(extract_ftl_keys(include_str!("../locales/en-US/mcp.ftl")));
        }

        assert_eq!(
            ru_keys, en_keys,
            "Key sets in ru-RU and en-US must match 100%"
        );
        assert!(!ru_keys.is_empty());

        let mut dummy_args = FluentArgs::new();
        for name in [
            "error",
            "status",
            "message",
            "raw",
            "pid",
            "max_safe_pid",
            "direction",
            "pivot",
            "remaining",
            "pages",
            "page",
            "seed",
            "timestamp",
            "name",
            "exposed",
            "format",
            "field",
            "operation",
            "path",
            "dir",
            "value",
            "kind",
            "op",
            "rating",
            "variants",
            "order",
            "max",
            "size",
            "limit",
            "action",
            "variant",
            "session_url",
            "client_url",
            "url",
            "var",
        ] {
            dummy_args.set(name, "1");
        }

        for locale in ["ru", "en"] {
            TASK_LOCALE
                .scope(locale.to_string(), async {
                    for key in &ru_keys {
                        let rendered = translate(key, Some(&dummy_args));
                        assert!(
                            !rendered.trim().is_empty(),
                            "Empty translation for key '{key}' in locale '{locale}'"
                        );
                        assert_ne!(
                            rendered,
                            format!("[{key}]"),
                            "Missing translation for key '{key}' in locale '{locale}'"
                        );
                    }
                })
                .await;
        }
    }

    /// Verifies localization of all [`GelbooruError`] variants in `ru` and `en` via [`TASK_LOCALE`].
    #[tokio::test]
    async fn unit_i18n_gelbooru_error_variants_localized() {
        crate::init_gelbooru_i18n();

        let make_errors = || -> Vec<GelbooruError> {
            let json_err = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
            let xml_err = quick_xml::Error::Io(std::sync::Arc::new(std::io::Error::other("xml")));
            let xml_de_err = quick_xml::DeError::Custom("de".to_string());
            let io_err = std::io::Error::other("disk");

            #[allow(unused_mut)]
            let mut list = vec![
                GelbooruError::Middleware("mw".to_string()),
                GelbooruError::Network("net".to_string()),
                GelbooruError::Parse(json_err),
                GelbooruError::XmlParse("bad xml".to_string()),
                GelbooruError::XmlSerialize(xml_de_err),
                GelbooruError::XmlError(xml_err),
                GelbooruError::Io(io_err),
                GelbooruError::ApiError {
                    status: 500,
                    message: "boom".to_string(),
                },
                GelbooruError::NotFound,
                GelbooruError::Config("cfg".to_string()),
                GelbooruError::Unauthorized("unauth".to_string()),
            ];

            #[cfg(feature = "mcp")]
            list.push(GelbooruError::Mcp("mcp".to_string()));

            list
        };

        let ru_outputs: Vec<String> = TASK_LOCALE
            .scope("ru".to_string(), async {
                make_errors().into_iter().map(|e| e.to_string()).collect()
            })
            .await;

        let en_outputs: Vec<String> = TASK_LOCALE
            .scope("en".to_string(), async {
                make_errors().into_iter().map(|e| e.to_string()).collect()
            })
            .await;

        assert_eq!(ru_outputs.len(), en_outputs.len());
        for (ru, en) in ru_outputs.iter().zip(en_outputs.iter()) {
            assert!(!ru.starts_with('[') && !en.starts_with('['), "Fallback key rendered: {ru} / {en}");
            assert_ne!(ru, en, "Translations for ru and en must differ: {ru}");
        }

        assert!(ru_outputs[7].contains("Сервер Gelbooru вернул ошибку: 500 - boom"));
        assert!(en_outputs[7].contains("Gelbooru server returned error: 500 - boom"));
        assert_eq!(ru_outputs[8], "Объект не найден");
        assert_eq!(en_outputs[8], "Object not found");
    }

    /// Verifies locale isolation for [`Post`] model deserialization errors.
    #[tokio::test]
    async fn unit_i18n_post_timestamp_error_localized() {
        let invalid_post_json = r#"{
            "id": 1,
            "score": 0,
            "width": 100,
            "height": 100,
            "md5": "abc",
            "directory": "a/b",
            "image": "abc.jpg",
            "rating": "general",
            "change": 9223372036854775807,
            "tags": "1girl",
            "file_url": "https://example.com/abc.jpg",
            "status": "active"
        }"#;

        let err_ru = TASK_LOCALE
            .scope("ru".to_string(), async {
                serde_json::from_str::<Post>(invalid_post_json)
                    .unwrap_err()
                    .to_string()
            })
            .await;

        let err_en = TASK_LOCALE
            .scope("en".to_string(), async {
                serde_json::from_str::<Post>(invalid_post_json)
                    .unwrap_err()
                    .to_string()
            })
            .await;

        assert!(err_ru.contains("Невалидная временная метка Unix timestamp"), "ru: {err_ru}");
        assert!(err_en.contains("Invalid Unix timestamp"), "en: {err_en}");
    }

    /// Verifies that critical MCP security policy markers are preserved in both locales.
    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn unit_i18n_mcp_policy_markers_preserved() {
        use crate::GelbooruClient;
        use serde_json::json;

        for locale in ["ru", "en"] {
            TASK_LOCALE
                .scope(locale.to_string(), async move {
                    let client = GelbooruClient::default();
                    let readonly = client.mcp_builder().allow_mutations(false).build();
                    let mut_res = readonly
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

                    let default_server = client.mcp();
                    let err_io = crate::mcp::tools::resolve_file_path(
                        default_server.config(),
                        "test.jpg",
                        "posts_download(save_file)",
                    )
                    .unwrap_err()
                    .to_string();
                    assert!(err_io.contains("allow_file_io = false"));

                    let sandbox_dir =
                        std::env::temp_dir().join(format!("gelbooru_i18n_sandbox_{locale}"));
                    std::fs::create_dir_all(&sandbox_dir).unwrap();
                    let sandbox = client.mcp_builder().with_allowed_dir(&sandbox_dir).build();
                    let escape_err = crate::mcp::tools::resolve_file_path(
                        sandbox.config(),
                        "../escape.jpg",
                        "posts_download(save_file)",
                    )
                    .unwrap_err()
                    .to_string();
                    assert!(escape_err.contains(".."));
                    let _ = std::fs::remove_dir_all(&sandbox_dir);

                    let size_msg = crate::tr!(
                        "gelbooru-mcp-download-size-exceeded",
                        "size" => 100,
                        "limit" => 8
                    );
                    assert!(size_msg.contains("max_download_bytes"));
                })
                .await;
        }
    }
}
