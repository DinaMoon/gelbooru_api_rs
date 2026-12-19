//! Networking core and client facade for the Gelbooru API ([`GelbooruClient`], [`GelbooruClientBuilder`], [`HttpGateway`][crate::client::HttpGateway]).
//!
//! This module contains the central structures governing the library's network transport:
//! - Main client [`GelbooruClient`], coordinating requests to API routers and the media downloader;
//! - Builder [`GelbooruClientBuilder`] for configuring mirrors, authentication, timeouts, RPS/RPM limits, and experimental offset bypass;
//! - Compatibility gateway [`HttpGateway`][crate::client::HttpGateway] forwarding HTTP requests to the [`MoonClient`][moonclient::MoonClient] core;
//! - Out-Of-Memory (OOM) protection via bounded response reading [`GelbooruClient::read_response_text_bounded`][crate::client::GelbooruClient::read_response_text_bounded].
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // Create a client pointing at the official default endpoint
//!     let client = GelbooruClient::default();
//!
//!     let post = client.api().posts().get_by_id(12582330).await?;
//!     println!("Loaded post #{} ({}x{})", post.id, post.width, post.height);
//!     Ok(())
//! }
//! ```

use crate::reqwest;
use crate::reqwest_middleware::RequestBuilder;
use moonclient::MoonClient;
use secrecy::{ExposeSecret, SecretBox, SecretString};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::api::ApiRoutes;
#[cfg(feature = "download")]
use crate::download::Downloader;
use crate::error::{GelbooruError, Result};
use crate::hooks::GelbooruHook;
#[cfg(feature = "experimental")]
use crate::state::DEFAULT_OFFSET_LIMIT;

// Re-export session and storage types for convenience
pub use crate::state::{FileSessionStore, Session, SessionStore};

/// Official base mirror URL for the Gelbooru API (`https://gelbooru.com`).
pub const DEFAULT_BASE_URL: &str = "https://gelbooru.com";

/// Validates the optional `base_url` inside a [`Session`], preventing a panic inside the core constructor.
fn validate_session_base_url(session: &Session) -> Result<()> {
    if let Some(raw_url) = session
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let parsed = url::Url::parse(raw_url).map_err(|e| {
            GelbooruError::Config(crate::tr!(
                "gelbooru-err-invalid-base-url",
                "url" => raw_url,
                "error" => e.to_string()
            ))
        })?;
        if parsed.cannot_be_a_base() {
            return Err(GelbooruError::Config(crate::tr!(
                "gelbooru-err-invalid-base-url",
                "url" => raw_url,
                "error" => crate::tr!("gelbooru-err-non-hierarchical-url")
            )));
        }
    }
    Ok(())
}

/// Safe gateway wrapper maintaining 100% compatibility with router call sites.
///
/// Allows routers to call `.http.get()` or `.http.request()` without changing their source code,
/// forwarding all calls into the [`MoonClient`] transport core.
#[derive(Clone)]
pub struct HttpGateway {
    /// Internal networking core [`MoonClient`].
    pub(crate) core: MoonClient<GelbooruHook>,
}

impl HttpGateway {
    /// Creates an asynchronous `GET` request (through the core middleware chain).
    ///
    /// # Arguments
    ///
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    ///
    /// # Returns
    ///
    /// A configured [`RequestBuilder`].
    pub fn get<U: reqwest::IntoUrl>(&self, url: U) -> RequestBuilder {
        self.core.get(url)
    }

    /// Creates an asynchronous `POST` request (through the core middleware chain).
    ///
    /// # Arguments
    ///
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    pub fn post<U: reqwest::IntoUrl>(&self, url: U) -> RequestBuilder {
        self.core.post(url)
    }

    /// Creates an asynchronous `PUT` request (through the core middleware chain).
    ///
    /// # Arguments
    ///
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    pub fn put<U: reqwest::IntoUrl>(&self, url: U) -> RequestBuilder {
        self.core.put(url)
    }

    /// Creates an asynchronous `PATCH` request (through the core middleware chain).
    ///
    /// # Arguments
    ///
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    pub fn patch<U: reqwest::IntoUrl>(&self, url: U) -> RequestBuilder {
        self.core.patch(url)
    }

    /// Creates an asynchronous `DELETE` request (through the core middleware chain).
    ///
    /// # Arguments
    ///
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    pub fn delete<U: reqwest::IntoUrl>(&self, url: U) -> RequestBuilder {
        self.core.delete(url)
    }

    /// Creates an asynchronous request with an arbitrary HTTP method ([`Method`][crate::reqwest::Method]).
    ///
    /// # Arguments
    ///
    /// * `method` — HTTP method ([`Method`][crate::reqwest::Method]).
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    pub fn request<U: reqwest::IntoUrl>(&self, method: reqwest::Method, url: U) -> RequestBuilder {
        self.core.request(method, url)
    }
}

/// Manager for Booru client authentication sessions.
///
/// Provides methods to load, save, inspect, validate, and clear credentials
/// (`api_key` / `user_id` / `base_url`) in an attached [`SessionStore`]
/// (e.g., [`FileSessionStore`]) and in client memory.
#[derive(Clone)]
pub struct SessionManager {
    /// Reference to the parent [`GelbooruClient`].
    client: GelbooruClient,
}

impl SessionManager {
    /// Creates a new session manager bound to the given client.
    pub fn new(client: GelbooruClient) -> Self {
        Self { client }
    }

    /// Configures and attaches a persistent session storage provider.
    pub fn set_store(&self, store: impl SessionStore + 'static) {
        self.client.core.hook().set_session_store(Arc::new(store));
    }

    /// Returns `true` if a [`SessionStore`] is attached to the client.
    pub fn has_store(&self) -> bool {
        self.client.core.hook().get_session_store().is_some()
    }

    /// Loads a session from the attached store and activates it in client memory.
    ///
    /// Blocking disk reads are isolated on the Tokio blocking thread pool via
    /// [`tokio::task::spawn_blocking`]. If `session.base_url` differs from `client.base_url()`,
    /// logs a warning and continues loading.
    pub async fn load(&self) -> Result<Option<Session>> {
        let store_opt = self.client.core.hook().get_session_store();
        if let Some(store) = store_opt {
            let session_opt = tokio::task::spawn_blocking(move || store.load())
                .await
                .map_err(|_| GelbooruError::Config(crate::tr!("gelbooru-err-session-load-task")))??;

            if let Some(session) = &session_opt {
                if let Some(session_url) = session
                    .base_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let parsed_match = url::Url::parse(session_url)
                        .ok()
                        .is_some_and(|u| &u == self.client.base_url());
                    if !parsed_match {
                        log::warn!(
                            "{}",
                            crate::tr!(
                                "gelbooru-session-base-url-mismatch",
                                "session_url" => session_url,
                                "client_url" => self.client.base_url().as_str()
                            )
                        );
                    }
                }
                self.client.set_session(Some(session.clone()), false).await;
            }
            return Ok(session_opt);
        }
        Ok(None)
    }

    /// Persists the currently active in-memory session to the attached store.
    ///
    /// If `Session` is absent but both `api_key` and `user_id` are set, constructs a session
    /// automatically bound to the client's current `base_url`.
    pub async fn save(&self) -> Result<()> {
        let (mut session_opt, store_opt) = {
            let hook = self.client.core.hook();
            let state = hook.state.read().unwrap_or_else(|e| e.into_inner());
            (state.session.clone(), state.session_store.clone())
        };

        if session_opt.is_none()
            && let (Some(key), Some(uid)) = (self.client.api_key(), self.client.user_id())
        {
            session_opt = Some(
                Session::new(SecretString::from(key.expose_secret().to_string()), uid)
                    .with_base_url(self.client.base_url().as_str()),
            );
        }

        if let (Some(session), Some(store)) = (session_opt, store_opt) {
            tokio::task::spawn_blocking(move || store.save(&session))
                .await
                .map_err(|_| {
                    GelbooruError::Config(crate::tr!("gelbooru-err-session-save-task"))
                })??;
        }
        Ok(())
    }

    /// Checks whether a saved session exists in the attached backing store.
    pub fn exists(&self) -> bool {
        self.client
            .core
            .hook()
            .get_session_store()
            .is_some_and(|s| s.is_valid())
    }

    /// Checks whether a valid (non-empty) authentication session is active in client memory.
    pub fn is_valid(&self) -> bool {
        self.get().is_some_and(|s| s.is_valid())
    }

    /// Returns a clone of the currently active in-memory session.
    pub fn get(&self) -> Option<Session> {
        self.client.get_session()
    }

    /// Completely clears the active session from both client memory and the backing store.
    pub async fn clear(&self) -> Result<()> {
        let store_opt = self.client.core.hook().get_session_store();
        if let Some(store) = store_opt {
            tokio::task::spawn_blocking(move || store.clear())
                .await
                .map_err(|_| {
                    GelbooruError::Config(crate::tr!("gelbooru-err-session-clear-task"))
                })??;
        }
        self.client.set_session(None, false).await;
        Ok(())
    }
}

/// Builder for fine-grained configuration and initialization of [`GelbooruClient`].
///
/// Allows specifying custom mirrors, authentication credentials, rate limiting rules
/// (RPS / RPM), timeouts, and the offset wall bypass policy.
///
/// # Example
///
/// ```rust
/// use gelbooru_api_rs::GelbooruClient;
/// use std::time::Duration;
///
/// let client = GelbooruClient::builder()
///     .with_requests_per_second(3)
///     .with_timeout(Duration::from_secs(30))
///     .build();
///
/// assert_eq!(client.base_url().as_str(), "https://gelbooru.com/");
/// ```
pub struct GelbooruClientBuilder {
    /// Base URL of the target server ([String]).
    base_url: String,
    /// Whether the base URL was explicitly overridden via `with_base_url`.
    base_url_explicit: bool,
    /// Protected user API key wrapped in [`SecretString`].
    api_key: Option<SecretString>,
    /// Numeric or string user identifier ([Option]\<[String]\>).
    user_id: Option<String>,
    /// Preloaded authentication session ([Option]\<[`Session`]\>).
    session: Option<Session>,
    /// Attached session storage provider ([Option]\<[`Arc`]\<dyn [`SessionStore`]\>\>).
    session_store: Option<Arc<dyn SessionStore>>,
    /// Rate limiting rules in `(requests, time_window)` format.
    limits: Vec<(u32, Duration)>,
    /// Maximum number of retry attempts on transient network failures ([u32]).
    max_retries: u32,
    /// Hard timeout for waiting on a network response ([Option]\<[`Duration`]\>).
    timeout: Option<Duration>,
    /// Automatic offset wall (`Too deep`) bypass via ID cursor (enabled by default).
    #[cfg(feature = "experimental")]
    auto_offset_bypass: bool,
    /// Item offset threshold (`pid * limit`) after which ID-based offset reset activates.
    #[cfg(feature = "experimental")]
    offset_limit: u32,
}

impl Default for GelbooruClientBuilder {
    /// Creates a builder with default settings (equivalent to [`GelbooruClientBuilder::new`]).
    fn default() -> Self {
        Self::new()
    }
}

impl GelbooruClientBuilder {
    /// Starts constructing a builder with default settings.
    ///
    /// Defaults:
    /// - Base URL [`DEFAULT_BASE_URL`];
    /// - Rate limits: 5 requests per second and 90 requests per minute;
    /// - Up to 3 automatic retries on failure;
    /// - 60-second timeout;
    /// - With `experimental` enabled: automatic offset wall bypass enabled (`offset_limit = 1_000`).
    pub fn new() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            base_url_explicit: false,
            api_key: None,
            user_id: None,
            session: None,
            session_store: None,
            limits: vec![
                (5, Duration::from_secs(1)),   // Default limit: 5 requests per second
                (90, Duration::from_secs(60)), // Default limit: 90 requests per minute
            ],
            max_retries: 3,
            timeout: Some(Duration::from_secs(60)),
            #[cfg(feature = "experimental")]
            auto_offset_bypass: true,
            #[cfg(feature = "experimental")]
            offset_limit: DEFAULT_OFFSET_LIMIT,
        }
    }

    /// Sets a custom API base URL.
    ///
    /// # Arguments
    ///
    /// * `base_url` — Mirror URL string (e.g., `"https://gelbooru.com"`).
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self.base_url_explicit = true;
        self
    }

    /// Sets the maximum number of automatic retry attempts on network failures.
    ///
    /// # Arguments
    ///
    /// * `retries` — Retry count (defaults to `3`, [u32]).
    pub fn with_max_retries(mut self, retries: u32) -> Self {
        self.max_retries = retries;
        self
    }

    /// Sets a hard response timeout applied to all requests.
    ///
    /// # Arguments
    ///
    /// * `timeout` — Timeout duration ([`Duration`], e.g., [`Duration::from_secs`]`(30)`).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Disables response timeouts (wait indefinitely).
    ///
    /// Useful when downloading large media files or operating on slow connections.
    pub fn with_infinite_timeout(mut self) -> Self {
        self.timeout = None;
        self
    }

    /// Configures authentication credentials for accessing the Gelbooru API.
    ///
    /// Accepts any type convertible into [`SecretString`] (e.g., `&str` or [`String`]),
    /// automatically wrapping the key to prevent accidental leaks.
    ///
    /// # Arguments
    ///
    /// * `api_key` — Personal user API key.
    /// * `user_id` — Numeric or string user profile ID.
    pub fn with_auth(
        mut self,
        api_key: impl Into<SecretString>,
        user_id: impl Into<String>,
    ) -> Self {
        self.api_key = Some(api_key.into());
        self.user_id = Some(user_id.into());
        self.session = None;
        self
    }

    /// Attaches an existing [`Session`] to the client builder.
    ///
    /// If `session.base_url` is set and `with_base_url` has not been called explicitly,
    /// automatically switches the client's base URL to the one from the session.
    pub fn with_session(mut self, session: Session) -> Self {
        if !self.base_url_explicit
            && let Some(url) = session
                .base_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            self.base_url = url.to_string();
        }
        self.api_key = Some(session.api_key.clone());
        self.user_id = Some(session.user_id.clone());
        self.session = Some(session);
        self
    }

    /// Attaches a custom [`SessionStore`] provider.
    pub fn with_session_store(mut self, store: impl SessionStore + 'static) -> Self {
        self.session_store = Some(Arc::new(store));
        self
    }

    /// Internal variant accepting a pre-wrapped `Arc<dyn SessionStore>`.
    pub(crate) fn with_session_store_arc(mut self, store: Arc<dyn SessionStore>) -> Self {
        self.session_store = Some(store);
        self
    }

    /// Attaches a disk-backed [`FileSessionStore`] at the specified path.
    pub fn with_session_file(self, path: impl Into<PathBuf>) -> Self {
        self.with_session_store(FileSessionStore::new(path))
    }

    /// Clears all preset rate limiting rules.
    ///
    /// Useful when you want to define a custom rate-limit strategy from scratch.
    pub fn clear_limits(mut self) -> Self {
        self.limits.clear();
        self
    }

    /// Adds a custom rate limiting rule.
    ///
    /// # Arguments
    ///
    /// * `requests` — Maximum allowed requests within the window ([u32]).
    /// * `window` — Time window duration ([`Duration`]).
    pub fn add_limit(mut self, requests: u32, window: Duration) -> Self {
        self.limits.retain(|(_, d)| *d != window);
        if requests > 0 && !window.is_zero() {
            self.limits.push((requests, window));
        }
        self
    }

    /// Configures the requests-per-second (RPS) limit to prevent IP bans.
    ///
    /// # Arguments
    ///
    /// * `rps` — Maximum number of requests sent per second ([u32]).
    pub fn with_requests_per_second(self, rps: u32) -> Self {
        self.add_limit(rps, Duration::from_secs(1))
    }

    /// Configures the requests-per-minute (RPM) limit to control sustained load.
    ///
    /// # Arguments
    ///
    /// * `rpm` — Maximum number of requests sent per 60 seconds ([u32]).
    pub fn with_requests_per_minute(self, rpm: u32) -> Self {
        self.add_limit(rpm, Duration::from_secs(60))
    }

    /// Enables or disables automatic offset wall (`Too deep`) bypass via an ID cursor.
    ///
    /// When enabled (defaults to `true`), [`PostsRoutes::get_list`][crate::api::posts::PostsRoutes::get_list]
    /// requests with deep offsets (`pid * limit >= offset_limit`) transparently reset `pid` using an `id:<` / `id:>` cursor.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `enabled` — `true` to enable offset wall bypass, `false` for default API behavior ([bool]).
    #[cfg(feature = "experimental")]
    pub fn with_offset_bypass(mut self, enabled: bool) -> Self {
        self.auto_offset_bypass = enabled;
        self
    }

    /// Sets the offset threshold (`offset_limit`) after which ID-cursor offset reset triggers.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `limit` — Offset threshold in items (defaults to `1_000`, [u32]).
    #[cfg(feature = "experimental")]
    pub fn with_offset_limit(mut self, limit: u32) -> Self {
        self.offset_limit = limit;
        self
    }

    /// Builds the configured [`GelbooruClient`] instance.
    ///
    /// # Returns
    ///
    /// A ready-to-use [`GelbooruClient`].
    pub fn build(self) -> GelbooruClient {
        // Automatically register localization dictionaries when the first client is built
        crate::init_gelbooru_i18n();

        let hook = GelbooruHook::new();

        // Pass the protected SecretString token, session, and store directly into hook state
        {
            let mut w = hook.state.write().unwrap_or_else(|e| e.into_inner());
            w.session_store = self.session_store;
            if let Some(session) = self.session {
                w.api_key = Some(session.api_key.clone());
                w.user_id = Some(session.user_id.clone());
                w.session = Some(session);
            } else if let (Some(key), Some(uid)) = (self.api_key, self.user_id) {
                let session = Session::new(key.clone(), uid.clone())
                    .with_base_url(self.base_url.clone());
                w.api_key = Some(key);
                w.user_id = Some(uid);
                w.session = Some(session);
            }
        }

        #[cfg(feature = "experimental")]
        {
            hook.set_offset_bypass(self.auto_offset_bypass);
            hook.set_offset_limit(self.offset_limit);
        }

        // Use a standard Chrome User-Agent so Gelbooru CDN does not return 403 HTML challenges
        let mut builder = MoonClient::builder(hook)
                .with_base_url(&self.base_url)
                .with_app_name("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/127.0.0.0 Safari/537.36")
                .with_max_retries(self.max_retries);

        if let Some(t) = self.timeout {
            builder = builder.with_timeout(t);
        } else {
            builder = builder.with_infinite_timeout();
        }

        builder = builder.clear_limits();
        for (count, duration) in self.limits {
            builder = builder.add_limit(count, duration);
        }

        let core = builder.build();
        let http = HttpGateway { core: core.clone() };

        GelbooruClient { core, http }
    }
}

/// Primary client struct for interacting with the Gelbooru API.
///
/// Wraps the [`MoonClient`] transport core, natively supports protected API keys
/// via [`SecretString`], and provides convenient access to [`ApiRoutes`] routers.
///
/// # Example
///
/// ```rust
/// use gelbooru_api_rs::GelbooruClient;
///
/// let client = GelbooruClient::default();
/// assert_eq!(client.base_url().as_str(), "https://gelbooru.com/");
/// ```
#[derive(Clone)]
pub struct GelbooruClient {
    /// Shared networking core [`MoonClient`].
    pub(crate) core: MoonClient<GelbooruHook>,
    /// Compatibility gateway for router calls ([`HttpGateway`]).
    pub http: HttpGateway,
}

impl Default for GelbooruClient {
    /// Creates a client using the official base URL ([`DEFAULT_BASE_URL`]) and default settings.
    fn default() -> Self {
        Self::new(None::<String>)
    }
}

impl GelbooruClient {
    /// Creates a new Gelbooru client instance with default settings.
    ///
    /// # Arguments
    ///
    /// * `base_url` — Optional base server URL (defaults to [`DEFAULT_BASE_URL`] when [`None`]).
    pub fn new(base_url: impl Into<Option<String>>) -> Self {
        let url_str = base_url
            .into()
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        GelbooruClientBuilder::new().with_base_url(url_str).build()
    }

    /// Creates a [`GelbooruClientBuilder`] for fine-grained client configuration.
    pub fn builder() -> GelbooruClientBuilder {
        GelbooruClientBuilder::new()
    }

    /// Creates a [`GelbooruClient`] from process environment variables.
    ///
    /// Reads:
    /// - `GELBOORU_API_KEY` *(required)* — personal Gelbooru API key (wrapped in [`SecretString`]).
    /// - `GELBOORU_USER_ID` *(required)* — numeric or string user ID.
    /// - `GELBOORU_API_ENDPOINT` (or fallback `API_GELBOORU`, *optional*) — custom API base URL.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError::Config`] with a localized message naming the exact
    /// missing variable(s) (`GELBOORU_API_KEY`, `GELBOORU_USER_ID`, or both).
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use gelbooru_api_rs::GelbooruClient;
    ///
    /// let client = GelbooruClient::from_env()?;
    /// # Ok::<(), gelbooru_api_rs::GelbooruError>(())
    /// ```
    pub fn from_env() -> Result<Self> {
        let api_key = std::env::var("GELBOORU_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let user_id = std::env::var("GELBOORU_USER_ID")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let (api_key, user_id) = match (api_key, user_id) {
            (Some(k), Some(u)) => (k, u),
            (None, None) => {
                return Err(GelbooruError::Config(crate::tr!(
                    "gelbooru-err-env-missing-both"
                )));
            }
            (None, Some(_)) => {
                return Err(GelbooruError::Config(crate::tr!(
                    "gelbooru-err-env-missing-key",
                    "var" => "GELBOORU_API_KEY"
                )));
            }
            (Some(_), None) => {
                return Err(GelbooruError::Config(crate::tr!(
                    "gelbooru-err-env-missing-key",
                    "var" => "GELBOORU_USER_ID"
                )));
            }
        };

        let base_url = std::env::var("GELBOORU_API_ENDPOINT")
            .ok()
            .or_else(|| std::env::var("API_GELBOORU").ok())
            .filter(|s| !s.trim().is_empty());

        let mut builder = Self::builder().with_auth(api_key, user_id);
        if let Some(url) = base_url {
            builder = builder.with_base_url(url);
        }

        Ok(builder.build())
    }

    /// Creates a client directly from a [`Session`], validating `session.base_url` if present.
    pub fn from_session(session: Session) -> Result<Self> {
        validate_session_base_url(&session)?;
        Ok(Self::builder().with_session(session).build())
    }

    /// Creates a client and loads a session from the provided [`SessionStore`].
    ///
    /// If the store is empty, returns a client with the store attached in guest mode.
    pub async fn from_session_store(store: impl SessionStore + 'static) -> Result<Self> {
        let store_arc: Arc<dyn SessionStore> = Arc::new(store);
        let store_for_load = store_arc.clone();
        let session_opt = tokio::task::spawn_blocking(move || store_for_load.load())
            .await
            .map_err(|_| GelbooruError::Config(crate::tr!("gelbooru-err-session-load-task")))??;

        let mut builder = Self::builder().with_session_store_arc(store_arc);
        if let Some(session) = session_opt {
            validate_session_base_url(&session)?;
            builder = builder.with_session(session);
        }
        Ok(builder.build())
    }

    /// Creates a client attaching a [`FileSessionStore`] at the given path and loads the session if the file exists.
    pub async fn from_session_file(path: impl Into<PathBuf>) -> Result<Self> {
        Self::from_session_store(FileSessionStore::new(path)).await
    }

    /// Provides access to the [`SessionManager`].
    pub fn session(&self) -> SessionManager {
        SessionManager::new(self.clone())
    }

    /// Returns the structured API router tree ([`ApiRoutes`]).
    pub fn api(&self) -> ApiRoutes {
        ApiRoutes::new(self.clone())
    }

    /// Returns the streaming file download module ([`Downloader`]).
    ///
    /// 💾 **Available only when the `download` feature is enabled!**
    #[cfg(feature = "download")]
    pub fn downloader(&self) -> Downloader {
        Downloader::new(self.clone())
    }

    /// Creates a ready-to-use built-in `GelbooruMcpServer` with default settings.
    ///
    /// Available when the `mcp` feature is active (enabled by default).
    #[cfg(feature = "mcp")]
    pub fn mcp(&self) -> crate::mcp::GelbooruMcpServer {
        crate::mcp::GelbooruMcpServer::new(self.clone())
    }

    /// Creates an `McpServerBuilder` for fine-grained configuration of the built-in MCP server.
    ///
    /// Available when the `mcp` feature is active (enabled by default).
    #[cfg(feature = "mcp")]
    pub fn mcp_builder(&self) -> crate::mcp::McpServerBuilder {
        crate::mcp::GelbooruMcpServer::builder(self.clone())
    }

    /// Creates an asynchronous `GET` request (through the core middleware chain).
    ///
    /// # Arguments
    ///
    /// * `url` — Target request URL (any type implementing [`IntoUrl`][crate::reqwest::IntoUrl]).
    pub fn get<U: reqwest::IntoUrl>(&self, url: U) -> RequestBuilder {
        self.core.get(url)
    }

    /// Returns a reference to the API base URL ([`Url`][url::Url]).
    pub fn base_url(&self) -> &url::Url {
        self.core.base_url()
    }

    /// Returns a reference to the underlying uninstrumented [`reqwest::Client`].
    pub fn inner(&self) -> &reqwest::Client {
        self.core.inner()
    }

    /// Returns a reference to the client's `User-Agent` header string.
    pub fn user_agent(&self) -> &str {
        self.core.user_agent()
    }

    /// Returns a copy of the protected API key wrapped in [`SecretBox`].
    pub fn api_key(&self) -> Option<SecretBox<str>> {
        let hook = self.core.hook();
        let state = hook.state.read().unwrap_or_else(|e| e.into_inner());
        state
            .api_key
            .as_ref()
            .map(|k| SecretBox::new(Box::from(k.expose_secret())))
    }

    /// Returns a copy of the user identifier (`user_id`, [Option]\<[String]\>).
    pub fn user_id(&self) -> Option<String> {
        let hook = self.core.hook();
        let state = hook.state.read().unwrap_or_else(|e| e.into_inner());
        state.user_id.clone()
    }

    /// Sets or updates client authentication parameters at runtime.
    ///
    /// # Arguments
    ///
    /// * `api_key` — Optional API key (automatically wrapped in [`SecretString`]).
    /// * `user_id` — Optional user identifier.
    pub fn set_auth(
        &self,
        api_key: Option<impl Into<SecretString>>,
        user_id: Option<impl Into<String>>,
    ) {
        let secret_key = api_key.map(|k| k.into());
        let uid = user_id.map(|u| u.into());
        let base_url = self.base_url().as_str().to_string();
        self.core
            .hook()
            .set_auth_with_base_url(secret_key, uid, Some(base_url));
    }

    /// Attaches a [`SessionStore`] provider to a running client.
    pub fn set_session_store(&self, store: impl SessionStore + 'static) {
        self.core.hook().set_session_store(Arc::new(store));
    }

    /// Sets or clears the in-memory authentication session.
    ///
    /// If `save == true`, automatically persists changes to the attached [`SessionStore`].
    pub async fn set_session(&self, session: Option<Session>, save: bool) {
        self.core.hook().set_session(session);
        if save
            && let Err(e) = self.session().save().await
        {
            log::warn!(
                "{}",
                crate::tr!("gelbooru-session-save-failed", "error" => e.to_string())
            );
        }
    }

    /// Retrieves a clone of the currently active in-memory session.
    pub fn get_session(&self) -> Option<Session> {
        self.core.hook().get_session()
    }

    /// Returns `true` if the client holds a non-empty pair of authentication credentials.
    pub fn is_authorized(&self) -> bool {
        self.get_session().is_some_and(|s| s.is_valid())
    }

    /// Verifies that the client is authorized (has valid `api_key` and `user_id`).
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError::Unauthorized`] if the client is not authorized.
    pub fn ensure_authorized(&self) -> Result<()> {
        if !self.is_authorized() {
            return Err(GelbooruError::Unauthorized(crate::tr!(
                "gelbooru-err-auth-required"
            )));
        }
        Ok(())
    }

    // --- EXPERIMENTAL OFFSET RESET CONTROLS ---

    /// Enables or disables automatic offset wall (`Too deep`) bypass at runtime.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `enabled` — `true` to enable automatic offset reset, `false` to disable it ([bool]).
    #[cfg(feature = "experimental")]
    pub fn set_offset_bypass(&self, enabled: bool) {
        self.core.hook().set_offset_bypass(enabled);
    }

    /// Returns `true` if automatic offset wall bypass is active.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub fn is_offset_bypass_enabled(&self) -> bool {
        self.core.hook().is_offset_bypass_enabled()
    }

    /// Changes the offset threshold (`offset_limit`) at which ID-based offset reset triggers.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `limit` — Offset threshold in items (defaults to `1_000`, [u32]).
    #[cfg(feature = "experimental")]
    pub fn set_offset_limit(&self, limit: u32) {
        self.core.hook().set_offset_limit(limit);
    }

    /// Returns the current offset threshold (`offset_limit`) for automatic ID-based offset resets.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub fn offset_limit(&self) -> u32 {
        self.core.hook().offset_limit()
    }

    // --- RATE LIMIT AND TIMEOUT CONTROLS ---

    /// Adds or updates a specific rate limiting rule.
    ///
    /// # Arguments
    ///
    /// * `requests` — Maximum number of requests per window ([u32]).
    /// * `window` — Window duration ([`Duration`]).
    pub fn set_limit(&self, requests: u32, window: Duration) {
        self.core.set_limit(requests, window);
    }

    /// Sets the requests-per-second (RPS) limit.
    ///
    /// # Arguments
    ///
    /// * `rps` — Maximum requests per second ([u32]).
    pub fn set_requests_per_second(&self, rps: u32) {
        self.core.set_requests_per_second(rps);
    }

    /// Sets the requests-per-minute (RPM) limit.
    ///
    /// # Arguments
    ///
    /// * `rpm` — Maximum requests per minute ([u32]).
    pub fn set_requests_per_minute(&self, rpm: u32) {
        self.core.set_requests_per_minute(rpm);
    }

    /// Replaces all active rate limiting rules in bulk.
    ///
    /// # Arguments
    ///
    /// * `limits` — List of rules in `(requests, time_window)` format.
    pub fn set_limits_bulk(&self, limits: Vec<(u32, Duration)>) {
        self.core.set_limits_bulk(limits);
    }

    /// Sets the response timeout for all subsequent requests.
    ///
    /// # Arguments
    ///
    /// * `timeout` — Optional timeout duration ([Option]\<[`Duration`]\>).
    pub fn set_timeout(&self, timeout: Option<Duration>) {
        self.core.set_timeout(timeout);
    }

    /// Reads the raw response body with a memory buffer cap (bounded read).
    ///
    /// Protects the application against Out-Of-Memory (OOM) errors from abnormally large error pages.
    ///
    /// # Arguments
    ///
    /// * `response` — Raw server response ([`Response`][crate::reqwest::Response]).
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`] on chunk read failures or if [`max_response_size`][Self::max_response_size] is exceeded.
    pub async fn read_response_text_bounded(
        &self,
        response: reqwest::Response,
    ) -> crate::error::Result<String> {
        let max_size = self.core.max_response_size();
        moonclient::response::read_response_text_bounded(response, max_size)
            .await
            .map_err(Into::into)
    }

    /// Dynamically updates the maximum allowed response body size in bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` — New response body size limit in bytes ([usize]).
    pub fn set_max_response_size(&self, bytes: usize) {
        self.core.set_max_response_size(bytes);
    }

    /// Returns the currently configured response body size limit in bytes ([usize]).
    pub fn max_response_size(&self) -> usize {
        self.core.max_response_size()
    }

    // --- REQUEST EXECUTION AND STREAMING ---

    /// Executes an asynchronous HTTP request with response deserialization.
    ///
    /// Uses the generic [`FromResponse`][moonclient::response::FromResponse] trait. Gelbooru-specific errors
    /// (including the `"Too deep"` offset wall) are automatically mapped into [`GelbooruError`].
    ///
    /// # Arguments
    ///
    /// * `request` — Configured request builder ([`RequestBuilder`]).
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`] on network failure, HTTP status error, or deserialization error.
    pub async fn execute<T>(&self, request: RequestBuilder) -> Result<T>
    where
        T: moonclient::response::FromResponse,
    {
        self.core.execute(request).await.map_err(Into::into)
    }

    /// Downloads a file as a raw byte buffer ([`Bytes`][bytes::Bytes]).
    ///
    /// # Arguments
    ///
    /// * `request` — Configured request builder ([`RequestBuilder`]).
    pub async fn download(&self, request: RequestBuilder) -> Result<bytes::Bytes> {
        self.core.download(request).await.map_err(Into::into)
    }

    /// Saves a downloaded file to a local disk path.
    ///
    /// # Arguments
    ///
    /// * `request` — Configured request builder ([`RequestBuilder`]).
    /// * `path` — Local destination path (implements `AsRef<`[`Path`][std::path::Path]`>`).
    pub async fn save_file(
        &self,
        request: RequestBuilder,
        path: impl AsRef<std::path::Path>,
    ) -> Result<()> {
        self.core.save_file(request, path).await.map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::RwLock;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "gelbooru_client_test_{label}_{}_{seq}",
            std::process::id()
        ))
    }

    struct MemoryStore(RwLock<Option<Session>>);

    impl MemoryStore {
        fn new() -> Self {
            Self(RwLock::new(None))
        }
    }

    impl SessionStore for MemoryStore {
        fn load(&self) -> Result<Option<Session>> {
            Ok(self.0.read().unwrap().clone())
        }
        fn save(&self, session: &Session) -> Result<()> {
            *self.0.write().unwrap() = Some(session.clone());
            Ok(())
        }
        fn is_valid(&self) -> bool {
            self.0.read().unwrap().is_some()
        }
        fn clear(&self) -> Result<()> {
            *self.0.write().unwrap() = None;
            Ok(())
        }
    }

    #[tokio::test]
    async fn unit_session_manager_file_and_memory_stores() {
        let dir = unique_temp_dir("mgr");
        let path = dir.join("gelbooru.session");

        let client = GelbooruClient::default();
        assert!(!client.is_authorized());
        assert!(matches!(
            client.ensure_authorized(),
            Err(GelbooruError::Unauthorized(_))
        ));

        let mgr = client.session();
        assert!(!mgr.has_store());
        assert!(!mgr.exists());
        assert!(!mgr.is_valid());

        mgr.set_store(FileSessionStore::new(&path));
        assert!(mgr.has_store());
        assert!(!mgr.exists());
        assert_eq!(mgr.load().await.unwrap(), None);

        let session = Session::new("secret_token_123456", "42000")
            .with_base_url("https://gelbooru.com/")
            .with_label("gelbooru")
            .with_created_at(1_700_000_000);

        client.set_session(Some(session.clone()), false).await;
        assert!(client.is_authorized());
        client.ensure_authorized().unwrap();
        assert!(!mgr.exists());

        client.set_session(Some(session.clone()), true).await;
        assert!(mgr.exists());
        assert!(mgr.is_valid());

        // Load into another client from the same .session file
        let restored = GelbooruClient::from_session_file(&path).await.unwrap();
        assert_eq!(restored.get_session(), Some(session.clone()));
        assert_eq!(restored.user_id().as_deref(), Some("42000"));
        assert_eq!(
            restored.api_key().unwrap().expose_secret(),
            "secret_token_123456"
        );

        mgr.clear().await.unwrap();
        assert!(!mgr.exists());
        assert!(!client.is_authorized());

        // Custom MemoryStore
        let mem_client = GelbooruClient::builder()
            .with_session_store(MemoryStore::new())
            .build();
        mem_client.set_auth(Some("mem_key_999"), Some("777"));
        mem_client.session().save().await.unwrap();
        assert!(mem_client.session().exists());
        mem_client.set_auth(None::<String>, None::<String>);
        assert!(!mem_client.is_authorized());
        let reloaded = mem_client.session().load().await.unwrap().unwrap();
        assert_eq!(reloaded.user_id, "777");
        assert!(mem_client.is_authorized());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unit_multi_booru_isolation_and_url_precedence() {
        let dir = unique_temp_dir("multi_booru");
        let gb_path = dir.join("gelbooru.session");
        let r34_path = dir.join("rule34.session");

        let gb_session = Session::new("gb_key_111", "111")
            .with_base_url("https://gelbooru.com/")
            .with_label("gelbooru");
        let r34_session = Session::new("r34_key_222", "222")
            .with_base_url("https://api.rule34.xxx/")
            .with_label("rule34");

        FileSessionStore::new(&gb_path).save(&gb_session).unwrap();
        FileSessionStore::new(&r34_path).save(&r34_session).unwrap();

        let gb_client = GelbooruClient::from_session_file(&gb_path).await.unwrap();
        let r34_client = GelbooruClient::from_session_file(&r34_path).await.unwrap();

        assert_eq!(gb_client.base_url().as_str(), "https://gelbooru.com/");
        assert_eq!(gb_client.user_id().as_deref(), Some("111"));
        assert_eq!(r34_client.base_url().as_str(), "https://api.rule34.xxx/");
        assert_eq!(r34_client.user_id().as_deref(), Some("222"));

        // Non-existent file returns an unauthorized client with the store attached
        let missing = GelbooruClient::from_session_file(dir.join("missing.session"))
            .await
            .unwrap();
        assert!(!missing.is_authorized());
        assert!(missing.session().has_store());

        // Explicit with_base_url takes precedence over session.base_url regardless of call order
        let c1 = GelbooruClient::builder()
            .with_base_url("https://safebooru.org")
            .with_session(r34_session.clone())
            .build();
        assert_eq!(c1.base_url().as_str(), "https://safebooru.org/");

        let c2 = GelbooruClient::builder()
            .with_session(r34_session.clone())
            .with_base_url("https://safebooru.org")
            .build();
        assert_eq!(c2.base_url().as_str(), "https://safebooru.org/");

        // from_session validates URLs
        let bad_url = Session::new("k", "u").with_base_url("not a valid url");
        assert!(matches!(
            GelbooruClient::from_session(bad_url),
            Err(GelbooruError::Config(_))
        ));

        let non_base = Session::new("k", "u").with_base_url("mailto:user@example.com");
        assert!(matches!(
            GelbooruClient::from_session(non_base),
            Err(GelbooruError::Config(_))
        ));

        let valid_from_session = GelbooruClient::from_session(r34_session).unwrap();
        assert_eq!(
            valid_from_session.base_url().as_str(),
            "https://api.rule34.xxx/"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unit_set_auth_synchronizes_session() {
        let client = GelbooruClient::builder()
            .with_base_url("https://api.rule34.xxx")
            .with_session(
                Session::new("initial_key", "10")
                    .with_base_url("https://api.rule34.xxx/")
                    .with_label("work"),
            )
            .build();

        client.set_auth(Some("rotated_key"), Some("20"));
        let updated = client.get_session().unwrap();
        assert_eq!(updated.api_key.expose_secret(), "rotated_key");
        assert_eq!(updated.user_id, "20");
        assert_eq!(updated.label.as_deref(), Some("work"));
        assert_eq!(updated.base_url.as_deref(), Some("https://api.rule34.xxx/"));

        client.set_auth(None::<String>, None::<String>);
        assert!(!client.is_authorized());
        assert_eq!(client.get_session(), None);
    }
}
