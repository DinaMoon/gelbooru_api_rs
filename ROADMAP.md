# ROADMAP.md: `gelbooru_api_rs`

## Stage 1 — Foundation & Architecture
- [x] Build crate on Rust Edition 2024 over `moonclient` (`features = ["xml"]`).
- [x] Configure `Cargo.toml` feature flags (`mcp`, `download`, `experimental`, `mutating-tests`, `strict-schema`), dual license (`MIT OR Apache-2.0`), `.gitignore`, and `.env.example`.
- [x] Create Project Fluent i18n bundles (`locales/en-US/` and `locales/ru-RU/`) with English fallback and 100% key symmetry test.
- [x] Create `AGENTS.MD`, `PROJECT_MEMORY.md`, and `ROADMAP.md`.

## Stage 2 — Core Client, Auth & Sessions
- [x] `src/lib.rs`: Crate docs, `init_gelbooru_i18n()`, `tr!` macro, and public re-exports.
- [x] `src/error.rs`: `GelbooruError` (localized via `crate::tr!`), `is_offset_wall()`, `From<moonclient::MoonError>`, `From<reqwest::Error>`.
- [x] `src/hooks.rs`: `GelbooruHook` (`api_key`/`user_id` injection, forced `json=1`, offset-bypass state).
- [x] `src/state.rs`: `Session` (redacted `SecretString`, constant-time equality, UTF-8 safe masking), `SessionStore`, atomic `FileSessionStore` (`0o600` on Unix), `GelbooruState`.
- [x] `src/client.rs`: `GelbooruClient`, `GelbooruClientBuilder`, `SessionManager`, `HttpGateway`, bounded response reading.

## Stage 3 — API Routers, Filters & Models
- [x] `src/api/enums.rs`: `define_extensible_enum!`, `Rating`, `PostStatus` (with `strict-schema`), `SortField`, `SortOrder`, `TagSortField`.
- [x] `src/api/filters.rs`: Fluent `PostFilters`, `TagFilters`, `SearchTag`, `Comparison`, ID-cursor helpers (`experimental`).
- [x] `src/api/posts.rs`: `PostsRoutes` (`get_list`, `get_by_id`, `paginate`), adaptive ID-cursor offset wall bypass, `PostPaginator`.
- [x] `src/api/tags.rs`: `TagsRoutes` (`get_list`, `autocomplete`).
- [x] `src/models/`: `PaginationAttributes`, `GelbooruEntity`, `GelbooruResponse<T>`, `GelbooruXmlView<T>`, `Post`, `Tag`, `AutocompleteResult`.
- [ ] `src/api/comments.rs`: Implement comments endpoint router and `Comment` DTO (currently an empty stub file).

## Stage 4 — Streaming Media Downloader (`download` feature)
- [x] `src/download.rs`: `Downloader::download_post`, `DownloadProgress`, `DownloadResult`.
- [x] Automatic `Referer` header, `Content-Type` and HTML/XML stub detection, atomic `.bak` writes, local MD5 cache reuse.

## Stage 5 — Embedded MCP Server (`mcp` feature)
- [x] `src/mcp/config.rs`: `McpConfig`, `McpServerBuilder`, `McpToolGroup`, security policies.
- [x] `src/mcp/server.rs`: `GelbooruMcpServer` implementing `rmcp::ServerHandler` (`serve_stdio`, `serve_io`, `from_env`).
- [x] `src/mcp/tools/`: Full API coverage (`posts_search`, `posts_get`, `posts_paginate`, `tags_search`, `tags_autocomplete`, `posts_download`, `client_status`, `client_configure`).

## Stage 6 — Internationalization, Examples, Tests & Release Prep (`v0.7.0`)
- [x] Translate all doc comments, inline comments, `Cargo.toml`, tests, and examples to English; keep `README.ru.md` and `locales/ru-RU/` for Russian users.
- [x] Move remaining hardcoded error/test expectation strings in `src/` into `locales/{en-US,ru-RU}/client.ftl`.
- [x] Fix Russian language link in `README.md` (`README.ru.md`).
- [x] Bump crate version to `0.7.0` across `Cargo.toml`, `README.md`, `README.ru.md`, `src/lib.rs`, and `src/mcp/server.rs`.
- [x] Offline Fidelity Round-Trip tests (`tests/integration_test.rs`) and mock HTTP + duplex JSON-RPC MCP tests (`tests/mcp_integration_test.rs`).
- [x] Runnable examples covering posts, filters, tags, autocomplete, sessions, and MCP (`stdio` + host integration).
- [ ] Run live `fetch_*` test suite against production Gelbooru before tagging `v0.7.0` on GitHub / crates.io.
- [ ] Run `cargo clippy --all-targets --all-features -- -D warnings` and `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` as final pre-publish check.
