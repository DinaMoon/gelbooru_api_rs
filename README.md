# Gelbooru API Wrapper for Rust

[![Crates.io](https://img.shields.io/crates/v/gelbooru_api_rs.svg)](https://crates.io/crates/gelbooru_api_rs)
[![Documentation](https://docs.rs/gelbooru_api_rs/badge.svg)](https://docs.rs/gelbooru_api_rs)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

[Русский](README.ru.md) | **English**

An asynchronous, type-safe, and resilient Rust library for full-featured interaction with the [Gelbooru](https://gelbooru.com) platform API.

This crate is designed with a focus on strict data typing, memory safety, and network-layer stability when building high-load scrapers, bots, or content archivers.

## ✨ Key Features

* **Full Coverage of Core Endpoints**: Work with posts (`index.php?s=post`), tag metadata (`index.php?s=tag`), and autocomplete (`page=autocomplete2`).
* 🚦 **Multi-Level Rate Limiting**: Built-in preventive protection against bans from Gelbooru servers. The library uses an adaptive Token Bucket algorithm powered by `governor` for concurrent limit control (defaulting to 5 RPS / 90 RPM), preventing extra requests from being sent before a network window opens.
* 🔄 **Fault Tolerance (Retries)**: Automatic handling of transient network failures and server errors with configurable Exponential Backoff at the middleware chain level.
* 🔐 **In-Memory Secret Protection & `.session` Persistence**: `GELBOORU_API_KEY` is wrapped in `secrecy::SecretString`, and credentials plus `base_url` for multiple Booru instances (Gelbooru, Rule34, Safebooru) can be persisted in `.session` files via `FileSessionStore` and `SessionManager` (`client.session()`).
* 🎯 **Flexible Fluent Filter Builder**: Type-safe construction of complex `PostFilters` search queries using `SearchTag`. Supports:
  * Logical negation (`not()`) and wildcards (`wildcard()`).
  * Numeric comparisons (`Comparison` for ID, Score, and dimensions).
  * Special search rules: by `Rating`, MD5 hash, author, and source.
  * Sorting controls, including deterministic seeded random sorting (`sort_random_with_seed`).
* 🧪 **Automatic ID-Based Offset Reset (`experimental` feature, enabled by default)**:
  Transparently bypasses Gelbooru's offset wall (`Too deep` when `offset > 1_000`) via cursor-based pagination (`id:<` / `id:<=` / `id:>` / `id:>=`) in both `PostsRoutes::get_list` and the sequential `PostPaginator` (threshold configurable via `with_offset_limit` / `set_offset_limit`).
* 🛡️ **Extensible Enums and Strict Schema Auditing (`strict-schema`)**:
  In production, unknown string values for ratings and statuses safely fall into `Other(String)`, while enabling `strict-schema` lets Serde immediately catch any server schema changes in tests.
* 💾 **Streaming Downloads with Progress Tracking (`download` feature)**: The `Downloader` module ensures safe disk writes via `.bak` files followed by atomic renaming. Includes callbacks for tracking download speed and byte progress.
* 🧩 **Bidirectional XML/JSON Support**: Standardized `GelbooruResponse<T>` response container with 100% serialization reversibility (Fidelity Round-Trip) and formatted XML export via `GelbooruXmlView<T>`.
* 🤖 **Built-in MCP Server (`mcp` feature, enabled by default)**: Ready-to-use Model Context Protocol server powered by `rmcp` (`client.mcp()` / `client.mcp_builder()`) with 100% Gelbooru API coverage, flexible security policies, and easy embedding into any application.

## 📦 Installation

Add the dependency to your `Cargo.toml`:

```toml
[dependencies]
gelbooru_api_rs = "0.7.0"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

### Enabling Optional Features

By default, the `experimental` and `mcp` features are enabled. To use the asynchronous file download module, enable the `download` feature:

```toml
[dependencies]
gelbooru_api_rs = { version = "0.7.0", features = ["download"] }
```

Available features:
* `mcp` *(enabled by default)* — built-in MCP server (`gelbooru_api_rs::mcp`) on top of `rmcp` and `base64`;
* `experimental` *(enabled by default)* — automatic offset reset via ID cursor (`id:<` / `id:>`) and `PostPaginator`;
* `download` — streaming media download module `Downloader`;
* `strict-schema` — disables `Other(String)` in `Rating` and `PostStatus` for strict schema auditing in tests;
* `mutating-tests` — allows executing mutating operations in live `fetch_` tests (unified standard with `shikimori_api`).

## 🚀 Usage

### 1. Searching Posts with Advanced Filtering

The library lets you build complex Gelbooru search queries via method chaining, verifying invariants at compile time.

```rust,no_run
use gelbooru_api_rs::{GelbooruClient, Result};
use gelbooru_api_rs::api::enums::{Rating, SortField, SortOrder};
use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize the client with authentication
    let client = GelbooruClient::builder()
        .with_auth(
            "your_api_key_here",
            "your_user_id_here",
        )
        .build();

    println!("--- 🔍 Searching for high-rated safe HD art ---");

    // Build the filter
    let filters = PostFilters::new()
        .with_tags(&["landscape", "clouds"])
        .with_filter(SearchTag::exclude("blue_sky")) // Exclude tag
        .with_filter(SearchTag::rating(Rating::General)) // General (safe-for-work) content only
        .with_filter(SearchTag::width(Comparison::GreaterOrEqual, 1920)) // Full HD or higher
        .with_filter(SearchTag::score(Comparison::Greater, 15)) // Site score above 15
        .with_filter(SearchTag::sort(SortField::Score, SortOrder::Desc)) // Sort by Score descending
        .with_limit(3);

    // Execute the request
    let response = client.api().posts().get_list(filters).await?;

    println!("Total found in database: {}", response.attributes.count);
    for post in response.data {
        println!("ID: {} | {}x{} | Score: {}", post.id, post.width, post.height, post.score);
        println!("File URL: {}", post.file_url);
        println!("Tags: {:?}", post.tags);
        println!("----------------------------------------");
    }

    Ok(())
}
```

### 2. Seamless Deep Pagination Past the Offset Wall (`experimental`)

```rust,no_run
use gelbooru_api_rs::{GelbooruClient, Result};
use gelbooru_api_rs::api::filters::PostFilters;

#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::default();

    // Automatic cursor paginator resets pid via id:< when approaching the offset wall
    let mut paginator = client.api().posts().paginate(
        PostFilters::new().with_tags(&["1girl"]).with_limit(100),
    );

    if let Some(page) = paginator.next_page().await? {
        println!("Posts received on page: {}", page.data.len());
    }

    Ok(())
}
```

### 3. Tag Search and Autocomplete

Work with tag metadata directly through the API.

```rust,no_run
use gelbooru_api_rs::{GelbooruClient, Result};
use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
use gelbooru_api_rs::api::filters::TagFilters;

#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::builder().build(); // Anonymous client without authentication

    // 1. Search tags by pattern (LIKE)
    let tag_filters = TagFilters::new()
        .with_name_pattern("rust%")
        .with_sorting(TagSortField::Count)
        .with_order(SortOrder::Desc)
        .with_limit(5);

    let tags_response = client.api().tags().get_list(tag_filters).await?;
    for tag in tags_response.data {
        println!("Tag: {} (Posts: {}, ID: {})", tag.name, tag.count, tag.id);
    }

    // 2. Fast prefix autocomplete
    let suggestions = client.api().tags().autocomplete("1girl", 5).await?;
    for item in suggestions {
        println!("Suggestion: {} ({})", item.value, item.post_count);
    }

    Ok(())
}
```

### 4. Asynchronous File Downloads with Progress (`download` feature)

Use the `Downloader` module for efficient streaming file downloads with easy integration into custom user interfaces.

```rust,no_run
#[cfg(feature = "download")]
use gelbooru_api_rs::{GelbooruClient, Result};
#[cfg(feature = "download")]
use gelbooru_api_rs::download::DownloadProgress;
#[cfg(feature = "download")]
use std::path::Path;

#[cfg(feature = "download")]
#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::builder().build();

    // 1. Fetch a post
    let post = client.api().posts().get_by_id(12582330).await?;

    // 2. Initialize Downloader and download the file
    let downloader = client.downloader();
    let download_dir = Path::new("./downloads");

    let result = downloader.download_post(&post, download_dir, Some(|progress| {
        match progress {
            DownloadProgress::Started { total_size } => {
                match total_size {
                    Some(size) => println!("Download started. Total file size: {} bytes", size),
                    None => println!("Download started. File size unknown"),
                }
            }
            DownloadProgress::Transferred { delta } => {
                // Invoked for each received data chunk
                println!("Received {} bytes", delta);
            }
        }
    })).await?;

    println!("\nFile successfully saved to: {:?}", result.path);
    println!("New file: {}, Size: {} bytes", result.is_new, result.size);

    Ok(())
}

#[cfg(not(feature = "download"))]
fn main() {
    println!("To run this example, build with the download feature: cargo run --features download");
}
```

### 5. Built-in MCP Server (`mcp`)

```rust,no_run
use gelbooru_api_rs::GelbooruClient;

#[tokio::main]
async fn main() -> gelbooru_api_rs::Result<()> {
    let client = GelbooruClient::default();

    // Launch standalone MCP server over stdin/stdout
    client.mcp().serve_stdio().await?;
    Ok(())
}
```

For fine-grained configuration (tool name prefix, group filtering, mutation policies, file I/O, and download size limits), use `client.mcp_builder()` as well as the ready-to-run examples `examples/mcp_stdio_server.rs` and `examples/mcp_host_integration.rs`.

### 6. Multi-Booru `.session` Storage (`FileSessionStore`)

```rust,no_run
use gelbooru_api_rs::{FileSessionStore, GelbooruClient, Result, Session};

#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::builder()
        .with_base_url("https://api.rule34.xxx")
        .with_session_store(FileSessionStore::new("rule34.session"))
        .build();

    let session = Session::new("your_api_key", "your_user_id")
        .with_base_url("https://api.rule34.xxx/")
        .with_label("rule34");
    client.set_session(Some(session), true).await;

    // Restore client with base URL and credentials from disk
    let restored = GelbooruClient::from_session_file("rule34.session").await?;
    restored.ensure_authorized()?;
    Ok(())
}
```

See `examples/session_manage.rs` for a full multi-profile walkthrough.

## 🧪 Testing

Local unit, doc, and fidelity tests against static fixtures:

```powershell
cargo test --all-features
```

Live network `fetch_` tests with strict schema auditing (`strict-schema`):

```powershell
$env:RUST_LOG="debug"; cargo test fetch_ --features experimental,strict-schema --release -- --ignored --test-threads=1
```

## 📂 Architecture

Interaction with all Gelbooru endpoints is logically separated into isolated routes:

* `client.api().posts()` — Post resource management:
  * `.get_list(filters)` — Fetch a list of posts with pagination, limits, custom filters, and automatic ID-based offset reset.
  * `.get_by_id(id)` — Quickly fetch a specific post by its ID.
  * `.paginate(filters)` — *(`experimental` feature)* Cursor-based `PostPaginator`.
* `client.api().tags()` — Tag metadata resource management:
  * `.get_list(filters)` — Search, filter, and paginate tags by name, pattern, or ID range.
  * `.autocomplete(term, limit)` — Call the optimized autocomplete endpoint.
* `client.session()` — [`SessionManager`] for saving, loading, validating, and clearing credentials via [`SessionStore`] / [`FileSessionStore`].
* `client.downloader()` — *(`download` feature)* Asynchronous file download module respecting the client's global timeouts and RPS/RPM limits.
* `client.mcp()` / `client.mcp_builder()` — *(`mcp` feature, default)* Built-in MCP server (`GelbooruMcpServer`) with 100% coverage of posts, tags, pagination, media downloads, and client configuration.

## ⚙️ Fine-Tuning Rate Limits

You can override the default anti-ban rate-limit settings at runtime without recreating the client:

```rust
use gelbooru_api_rs::GelbooruClient;
use std::time::Duration;

let client = GelbooruClient::builder().build();

// Reset limits and set custom ones: 10 requests per second and 150 per minute
client.set_requests_per_second(10);
client.set_requests_per_minute(150);

// Or configure a custom rule in a single call
client.set_limit(5, Duration::from_secs(2)); // At most 5 requests every 2 seconds
```

## 📄 License

This project is dual-licensed under your choice of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
