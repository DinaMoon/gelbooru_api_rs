//! Helper utilities, test environment setup, and fixtures for `gelbooru_api_rs` integration tests.
//!
//! Provides a unified infrastructure for running offline and live network tests:
//! - Loading `.env` variables and initializing `env_logger`;
//! - Automatically registering Project Fluent localization dictionaries ([`gelbooru_api_rs::init_gelbooru_i18n`]);
//! - Initializing a test [`gelbooru_api_rs::GelbooruClient`] with optional loading of
//!   `GELBOORU_API_KEY`, `GELBOORU_USER_ID`, and a custom mirror (`GELBOORU_API_ENDPOINT` / `API_GELBOORU`);
//! - Loading and strictly deserializing JSON fixtures from `tests/fixtures/`;
//! - Recursively normalizing `null` fields and comparing structures in Fidelity Round-Trip tests.
//!
//! ### Quick Start in Tests
//!
//! ```rust,ignore
//! use crate::common;
//!
//! #[tokio::test]
//! async fn my_test() {
//!     common::setup();
//!     let client = common::setup_client(false).await;
//!     // ...
//! }
//! ```

use gelbooru_api_rs::GelbooruClient;
use gelbooru_api_rs::api::filters::{PostFilters, SearchTag};
use gelbooru_api_rs::state::{FileSessionStore, SessionStore};
use secrecy::ExposeSecret;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;

/// Initializes the base test environment.
///
/// 1. Loads environment variables from `.env` (missing file is ignored silently;
///    syntax errors emit a warning);
/// 2. Initializes `env_logger` in test mode (`is_test = true`);
/// 3. Registers compiled localization dictionaries via [`gelbooru_api_rs::init_gelbooru_i18n`]
///    so messages format correctly across all tests.
///
/// Idempotent: repeated calls are safe and never panic.
#[allow(dead_code)]
pub fn setup() {
    if let Err(e) = dotenvy::dotenv()
        && !matches!(e, dotenvy::Error::Io(_))
    {
        eprintln!("⚠️ [dotenvy] Syntax error while parsing .env file: {}", e);
    }
    let _ = env_logger::builder().is_test(true).try_init();

    // Register gelbooru_api_rs localization dictionaries for all tests
    gelbooru_api_rs::init_gelbooru_i18n();
}

/// Polymorphic trait for passing an authentication source into [`setup_client`].
///
/// Accepts:
/// - `true` / `false` (`true` reads `GELBOORU_SESSION_FILE` or `"gelbooru.session"`, falling back to `.env`);
/// - `&str`, [`String`], [`PathBuf`], or [`Option`] pointing to a specific `.session` file.
#[allow(dead_code)]
pub trait IntoSessionTarget {
    /// Converts the target into `(enable_auth, optional_session_path)`.
    fn into_session_target(self) -> (bool, Option<PathBuf>);
}

impl IntoSessionTarget for bool {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        if self {
            let path_str = std::env::var("GELBOORU_SESSION_FILE")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "gelbooru.session".to_string());
            (true, Some(PathBuf::from(path_str)))
        } else {
            (false, None)
        }
    }
}

impl IntoSessionTarget for &str {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        (true, Some(PathBuf::from(self)))
    }
}

impl IntoSessionTarget for String {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        (true, Some(PathBuf::from(self)))
    }
}

impl IntoSessionTarget for PathBuf {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        (true, Some(self))
    }
}

impl IntoSessionTarget for Option<&str> {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        match self {
            Some(p) => (true, Some(PathBuf::from(p))),
            None => (false, None),
        }
    }
}

impl IntoSessionTarget for Option<String> {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        match self {
            Some(p) => (true, Some(PathBuf::from(p))),
            None => (false, None),
        }
    }
}

impl IntoSessionTarget for Option<PathBuf> {
    fn into_session_target(self) -> (bool, Option<PathBuf>) {
        match self {
            Some(p) => (true, Some(p)),
            None => (false, None),
        }
    }
}

/// Initializes a test [`GelbooruClient`] with polymorphic session or `.env` credential loading.
///
/// Automatically:
/// 1. Calls [`setup()`] to load `.env` and initialize logging;
/// 2. Reads a custom base endpoint from `GELBOORU_API_ENDPOINT` or `API_GELBOORU` (if set);
/// 3. Loads the `.session` file via [`FileSessionStore`] if present (adopting its `base_url` if env is unset);
/// 4. If no session file is found and auth is enabled, loads `GELBOORU_API_KEY` and `GELBOORU_USER_ID` from `.env`.
#[allow(dead_code)]
pub async fn setup_client(session_target: impl IntoSessionTarget) -> GelbooruClient {
    setup();

    let base_url = std::env::var("GELBOORU_API_ENDPOINT")
        .ok()
        .or_else(|| std::env::var("API_GELBOORU").ok())
        .filter(|s| !s.trim().is_empty());

    log::debug!("🌐 [Test Client] Target API endpoint: {:?}", base_url);

    let mut builder = GelbooruClient::builder();
    if let Some(url) = base_url {
        builder = builder.with_base_url(url);
    }

    let (enable_auth, session_path_opt) = session_target.into_session_target();
    let mut loaded_from_session = false;

    if enable_auth && let Some(session_path) = session_path_opt {
        if session_path.exists() {
            let store = FileSessionStore::new(&session_path);
            match store.load() {
                Ok(Some(session)) => {
                    log::info!(
                        "📖 [Session] Loaded session from {:?} (user_id: {}, api_key: {})",
                        session_path,
                        session.user_id,
                        session.masked_api_key()
                    );
                    builder = builder.with_session(session);
                    loaded_from_session = true;
                }
                Ok(None) => {
                    log::warn!("⚠️ [Session] File {:?} is empty", session_path);
                }
                Err(e) => {
                    log::error!(
                        "❌ [Session] Failed to read/parse file {:?}: {}",
                        session_path,
                        e
                    );
                }
            }
            builder = builder.with_session_store(store);
        } else {
            log::debug!(
                "🔍 [Session] Session file not found at {:?}, falling back to environment variables",
                session_path
            );
        }
    }

    if enable_auth && !loaded_from_session {
        let api_key = std::env::var("GELBOORU_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let user_id = std::env::var("GELBOORU_USER_ID")
            .ok()
            .filter(|s| !s.trim().is_empty());

        match (api_key, user_id) {
            (Some(key), Some(uid)) => {
                let preview = if key.len() > 8 {
                    format!("{}...", &key[..8])
                } else {
                    "***".to_string()
                };
                log::info!(
                    "🔐 [Auth] Loaded Gelbooru credentials (user_id: {}, api_key: {})",
                    uid,
                    preview
                );
                builder = builder.with_auth(key, uid);
            }
            _ => {
                log::warn!(
                    "⚠️ [Auth] GELBOORU_API_KEY / GELBOORU_USER_ID are not set — running anonymously"
                );
            }
        }
    }

    builder.build()
}

/// Creates a test client requiring `GELBOORU_API_KEY` and `GELBOORU_USER_ID` in `.env`.
///
/// For most live tests, prefer [`setup_client`].
#[allow(dead_code)]
pub fn create_test_client() -> GelbooruClient {
    setup();
    let api_key = std::env::var("GELBOORU_API_KEY").expect("GELBOORU_API_KEY not found in .env");
    let user_id = std::env::var("GELBOORU_USER_ID").expect("GELBOORU_USER_ID not found in .env");

    GelbooruClient::builder()
        .with_auth(api_key, user_id)
        .build()
}

/// Generic asynchronous helper for loading and parsing test JSON fixtures.
///
/// Reads `tests/fixtures/<filename>` and deserializes it into `T: DeserializeOwned`.
///
/// # Panics
///
/// Panics if the file is missing or its contents do not conform to the schema of `T`.
#[allow(dead_code)]
pub async fn load_json<T: DeserializeOwned>(filename: &str) -> T {
    let path = Path::new("tests/fixtures").join(filename);

    let content = fs::read_to_string(&path)
        .await
        .unwrap_or_else(|_| panic!("Test fixture file not found: {:?}", path));

    serde_json::from_str(&content)
        .unwrap_or_else(|e| panic!("JSON parse error in file {:?}: {}", path, e))
}

/// Recursively strips keys whose value is `null` from a [`serde_json::Value`] tree.
///
/// Eliminates false mismatches between omitted keys and explicit `null` values in server
/// responses, ensuring accurate Fidelity Round-Trip tests.
#[allow(dead_code)]
pub fn normalize_json_nulls(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.retain(|_, v| !v.is_null());
            for v in map.values_mut() {
                normalize_json_nulls(v);
            }
        }
        serde_json::Value::Array(vec) => {
            for v in vec {
                normalize_json_nulls(v);
            }
        }
        _ => {}
    }
}

/// Compares two [`serde_json::Value`] trees after normalizing omitted keys vs `null`.
///
/// Runs [`normalize_json_nulls`] on both values and asserts equality via
/// [`pretty_assertions::assert_eq!`].
#[allow(dead_code)]
pub fn assert_json_fidelity(
    mut raw_json: serde_json::Value,
    reserialized_json: serde_json::Value,
    msg: &str,
) {
    let mut normalized_reserialized = reserialized_json;

    normalize_json_nulls(&mut raw_json);
    normalize_json_nulls(&mut normalized_reserialized);

    pretty_assertions::assert_eq!(raw_json, normalized_reserialized, "{}", msg);
}

/// Helper for probing a live filter and saving the reference JSON fixture.
#[allow(dead_code)]
pub async fn probe_and_save(client: &GelbooruClient, tag: SearchTag, filename: &str) {
    let filters = PostFilters::new().with_filter(tag.clone()).with_limit(1);

    let url = format!("{}/index.php", client.base_url());

    let mut request = client
        .get(&url)
        .query(&[
            ("page", "dapi"),
            ("s", "post"),
            ("q", "index"),
            ("json", "1"),
            ("limit", "1"),
        ])
        .query(&filters);

    if let (Some(key), Some(uid)) = (client.api_key(), client.user_id()) {
        request = request.query(&[("api_key", key.expose_secret()), ("user_id", uid.as_ref())]);
    }

    let moonclient::response::Json(json_value): moonclient::response::Json<serde_json::Value> =
        client
            .execute(request)
            .await
            .expect("API request failed during probe_and_save");

    let has_data = json_value["post"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    assert!(has_data, "Filter {:?} returned no results!", tag);

    let path = format!("tests/fixtures/filters/{}.json", filename);
    if let Some(parent) = Path::new(&path).parent() {
        fs::create_dir_all(parent).await.unwrap();
    }

    let pretty = serde_json::to_string_pretty(&json_value).unwrap();
    let mut file = fs::File::create(&path).await.unwrap();
    file.write_all(pretty.as_bytes()).await.unwrap();

    println!("✅ Filter {:?} verified and saved to {}", tag, path);
}
