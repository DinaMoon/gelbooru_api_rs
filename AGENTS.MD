# AGENTS.MD: Architectural Manifesto & Developer Guide for `gelbooru_api_rs`

This document is the primary source of context for human developers and autonomous AI agents working on `gelbooru_api_rs`.
It defines the project vision, crate layout, engineering principles, security invariants, documentation rules, i18n policy, testing strategy, and project memory protocol.

---

## 1. Vision & Philosophy

**`gelbooru_api_rs`** (`v0.7.0`) is a high-performance, strongly typed, asynchronous Rust SDK (Edition 2024) for the **[Gelbooru](https://gelbooru.com) API** (and compatible Booru mirrors such as Rule34 and Safebooru), built on top of [`moonclient`](https://crates.io/crates/moonclient).

### Engineering Principles
- **Strict typing with extensible enums**: Response enums whose values come from the server (`Rating`, `PostStatus`) use `define_extensible_enum!` with an `Other(String)` fallback in production. Enabling the `strict-schema` feature compiles out `Other(String)` so tests immediately catch backend schema drift.
- **Single transport core (`moonclient`)**: All HTTP transport, middleware retries, token-bucket rate limiting (default: 5 RPS / 90 RPM), bounded response decoding (OOM protection), lifecycle hooks, and Project Fluent i18n go through `moonclient` (`version = "0.1", path = "../moonclient", features = ["xml"]`).
- **100% localized diagnostics (`crate::tr!` → `moonclient::tr!`)**: Every error message, `thiserror` `#[error(...)]` decorator, validation failure, log message, MCP tool description, and `src/` test `.expect(...)` message uses Project Fluent bundles (`locales/en-US/` and `locales/ru-RU/`). `en-US` and `ru-RU` key sets must remain 100% symmetric (enforced by `unit_i18n_all_ftl_keys_registered_and_symmetric`).
- **Language resolution & fallback**: `TASK_LOCALE` → `GLOBAL_LOCALE` → host OS locale (`sys-locale`) → `"en"`. Missing keys always fall back to `"en"`.
- **Flexible authentication & multi-Booru `.session` persistence**:
  - Supports anonymous guest mode and authenticated mode (`api_key` + `user_id` injected as query params by `GelbooruHook`, which also forces `json=1`).
  - `api_key` is wrapped in `secrecy::SecretString` in memory and compared in constant time via `subtle::ConstantTimeEq`.
  - `.session` files (`FileSessionStore` + `SessionManager`) persist credentials and optional `base_url`/`label` atomically (Unix mode `0o600`).
- **100% JSON & XML Fidelity**: `GelbooruResponse<T>` and `Post` perform lossless round-trip serialization preserving timezone offsets (`FixedOffset`), space-separated tags, string booleans (`"true"`/`"false"`), integer `post_locked` (`0`/`1`), and formatted XML export via `GelbooruResponse::to_xml`.
- **Experimental ID-cursor offset wall bypass (`experimental`, enabled by default)**: Transparently bypasses Gelbooru's `"Too deep"` limit (`offset > 1_000`) using `id:<` / `id:<=` / `id:>` / `id:>=` cursors in `PostsRoutes::get_list` and sequential `PostPaginator`.
- **Secure-by-default embedded MCP server (`mcp`, enabled by default)**: Built on `rmcp = "3.14"` (`client.mcp()` / `client.mcp_builder()`). Masks `api_key` (`expose_auth_credentials = false`), disables local file I/O (`allow_file_io = false`), enforces `allowed_dir` path-traversal checks, and caps base64 downloads (`max_download_bytes = Some(10 MiB)`).

### Local References (strictly read-only)
- `G:\Dev\Rust\crates\moonclient` — shared HTTP transport, rate limiter, retry middleware, and Fluent i18n engine.
- `G:\Dev\Rust\crates\shikimori_api` — sibling SDK conventions (`mutating-tests`, `strict-schema`, `i18n`, `src/mcp/`).
- `G:\Dev\Rust\crates\qbittorrent_webui_api\AGENTS.MD` — reference format for `AGENTS.MD`, `PROJECT_MEMORY.md`, and `ROADMAP.md`.

---

## 2. Crate Layout

```text
gelbooru_api_rs/
├── Cargo.toml                  # Crate manifest (v0.7.0; features: mcp, download, experimental, mutating-tests, strict-schema)
├── AGENTS.MD                   # Architectural manifesto and rules (this file)
├── PROJECT_MEMORY.md           # Persistent architectural invariants ([KEY:...])
├── ROADMAP.md                  # Implementation roadmap with checkboxes
├── README.md                   # Primary documentation (English)
├── README.ru.md                # Russian documentation mirror
├── .env.dist                   # Template for GELBOORU_API_KEY, GELBOORU_USER_ID, GELBOORU_API_ENDPOINT
├── locales/
│   ├── en-US/                  # English Fluent bundles (client.ftl, errors.ftl, models.ftl, mcp.ftl)
│   └── ru-RU/                  # Russian Fluent bundles (client.ftl, errors.ftl, models.ftl, mcp.ftl)
├── src/
│   ├── lib.rs                  # Crate root, init_gelbooru_i18n(), tr! macro, public re-exports, i18n unit tests
│   ├── error.rs                # GelbooruError (with is_offset_wall()), Result<T>, From<MoonError>
│   ├── hooks.rs                # GelbooruHook (api_key/user_id + json=1 query injection, offset-bypass settings)
│   ├── state.rs                # Session, SessionStore, FileSessionStore, GelbooruState, DEFAULT_OFFSET_LIMIT
│   ├── client.rs               # GelbooruClient, GelbooruClientBuilder, SessionManager, HttpGateway
│   ├── download.rs             # Streaming Downloader (feature `download`), .bak atomic writes, CDN HTML stub check
│   ├── api/
│   │   ├── mod.rs              # ApiRoutes coordinator (posts, tags)
│   │   ├── enums.rs            # define_extensible_enum!, Rating, PostStatus, SortField, SortOrder, TagSortField
│   │   ├── filters.rs          # PostFilters, TagFilters, SearchTag, Comparison, ID-cursor helpers
│   │   ├── posts.rs            # PostsRoutes (get_list, get_by_id, paginate) & PostPaginator
│   │   ├── tags.rs             # TagsRoutes (get_list, autocomplete)
│   │   └── comments.rs         # Placeholder (not yet wired into api::mod)
│   ├── models/
│   │   ├── mod.rs              # Re-exports (Post, Tag)
│   │   ├── common.rs           # PaginationAttributes, GelbooruEntity, GelbooruResponse<T>, GelbooruXmlView<T>
│   │   ├── post.rs             # Post DTO with lossless date/tag/bool/int serde helpers
│   │   └── tag.rs              # Tag and AutocompleteResult DTOs
│   └── mcp/
│       ├── mod.rs              # Public MCP facade & rmcp model re-exports
│       ├── config.rs           # McpConfig, McpServerBuilder, McpToolGroup, DEFAULT_MAX_DOWNLOAD_BYTES
│       ├── server.rs           # GelbooruMcpServer implementing rmcp::ServerHandler (serve_stdio, serve_io)
│       └── tools/
│           ├── mod.rs          # Registry, dispatch, schema helpers, security policies (resolve_file_path)
│           ├── posts.rs        # posts_search, posts_get
│           ├── posts_paginate.rs # posts_paginate (feature `experimental`)
│           ├── tags.rs         # tags_search, tags_autocomplete
│           ├── media.rs        # posts_download (download_base64, save_file, save_post)
│           └── client.rs       # client_status, client_configure
├── examples/                   # Runnable examples (demo*, get_post*, autocomplete_tag, session_manage, mcp_*)
└── tests/
    ├── common.rs               # Shared .env/logger/i18n setup, fixture loader, JSON null normalizer
    ├── fixtures/               # Reference JSON fixtures captured from Gelbooru API
    ├── integration_test.rs     # Offline Fidelity Round-Trip, XML export, and query encoding tests
    └── mcp_integration_test.rs # Offline mock HTTP + duplex JSON-RPC integration tests for MCP server
```

---

## 3. Documentation & Commenting Rules

1. **Language**: English for all Rust doc comments (`//!`, `///`), inline comments (`//`), `Cargo.toml` comments, tests, examples, and primary `README.md`. The Russian mirror lives in `README.ru.md`, and Russian Fluent strings live in `locales/ru-RU/`.
2. **Active intra-doc links**: Reference types, structs, enums, methods, and modules with clickable intra-doc links (e.g., ``[`GelbooruClient`]``, ``[`PostFilters`]``, ``[`GelbooruError::is_offset_wall`]``).
3. **Structured docs**: Document parameters in `# Arguments`, return values in `# Returns`, and failure modes in `# Errors` (when applicable).
4. **No hardcoded user-facing / error strings**: All `#[error(...)]`, `log::*`, validation errors, MCP descriptions, and `src/` `.expect(...)` strings must go through `crate::tr!(...)` with symmetric keys in both `locales/en-US/` and `locales/ru-RU/`.

---

## 4. Testing & Quality Gates

- **Offline unit & integration tests** (run by default): Cover i18n key symmetry and locale isolation, error localization, enum `strict-schema` behavior, `Session`/`FileSessionStore`, `SessionManager`, ID-cursor helpers, JSON/XML Fidelity Round-Trip against all fixtures in `tests/fixtures/`, MCP security policies, and mock HTTP + duplex JSON-RPC wire tests.
- **Live network tests** (`#[ignore = "Requires active network connection"]`): Prefixed with `fetch_*` (`fetch_posts_*`, `fetch_tags_*`, `fetch_download_post_ok`, `fetch_mcp_public_smoke_ok`). Run selectively with `cargo test fetch_ -- --ignored`.
- **Mandatory verification commands**:
  - `cargo test --all-features`
  - `cargo test --no-default-features`
  - `cargo clippy --all-targets --all-features -- -D warnings`
  - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`

---

## 5. Project Memory & Roadmap Protocol

- **`PROJECT_MEMORY.md`**: Records non-obvious invariants, Gelbooru API quirks, security defaults, and testing contracts under unique `[KEY:...]` tags.
- **`ROADMAP.md`**: Tracks completed and planned development stages with `- [x]` / `- [ ]` checkboxes and should be updated as milestones land.
