//! Network transaction lifecycle hooks and authentication plugin ([`GelbooruHook`][crate::hooks::GelbooruHook]).
//!
//! Integrates Gelbooru authentication and response format control into the `moonclient` networking core
//! by implementing the [`ClientHook`][moonclient::ClientHook] trait:
//! - Safely injects the protected `api_key` ([`SecretString`][secrecy::SecretString]) and `user_id` into query parameters;
//! - Automatically appends `json=1` to all API requests;
//! - Stores automatic ID-based offset reset settings when the `experimental` feature is enabled.
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::hooks::GelbooruHook;
//!
//! let hook = GelbooruHook::new();
//! hook.set_auth(Some("my_secret_key".into()), Some("12345".to_string()));
//! ```

use crate::reqwest_middleware::RequestBuilder;
use async_trait::async_trait;
use moonclient::ClientHook;
use moonclient::error::MoonError;
use secrecy::{ExposeSecret, SecretString};
use std::sync::Arc;

use crate::state::{GelbooruState, Session, SessionStore};

/// Authentication and response-format plugin hook for Gelbooru.
///
/// Responsible for safely injecting the protected `api_key` and `user_id` into query parameters
/// of outgoing network requests, and enforcing `json=1` for communicating with the imageboard's JSON API.
#[derive(Clone, Default)]
pub struct GelbooruHook {
    /// Thread-safe state containing the protected API key and client parameters ([`GelbooruState`]).
    pub(crate) state: Arc<std::sync::RwLock<GelbooruState>>,
}

impl GelbooruHook {
    /// Creates a new Gelbooru hook instance with default settings.
    ///
    /// # Returns
    ///
    /// An initialized [`GelbooruHook`] object.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets or updates authentication parameters in memory, synchronizing the active [`Session`] object.
    ///
    /// Accepts a protected [`SecretString`] to ensure the sensitive API key never accidentally
    /// leaks into logs or stack traces during debugging.
    ///
    /// # Arguments
    ///
    /// * `api_key` — Optional protected user API key ([Option]\<[`SecretString`]\>).
    /// * `user_id` — Optional user identifier ([Option]\<[String]\>).
    pub fn set_auth(&self, api_key: Option<SecretString>, user_id: Option<String>) {
        self.set_auth_with_base_url(api_key, user_id, None);
    }

    /// Sets or updates authentication parameters while preserving/filling `base_url` in [`Session`].
    pub(crate) fn set_auth_with_base_url(
        &self,
        api_key: Option<SecretString>,
        user_id: Option<String>,
        default_base_url: Option<String>,
    ) {
        let mut w = self.state.write().unwrap_or_else(|e| e.into_inner());
        w.api_key = api_key.clone();
        w.user_id = user_id.clone();

        match (api_key, user_id) {
            (Some(key), Some(uid)) => {
                let prev_base_url = w.session.as_ref().and_then(|s| s.base_url.clone());
                let prev_label = w.session.as_ref().and_then(|s| s.label.clone());
                let mut session = Session::new(key, uid);
                session.base_url = prev_base_url.or(default_base_url);
                session.label = prev_label;
                w.session = Some(session);
            }
            _ => {
                w.session = None;
            }
        }
    }

    /// Sets or clears the authentication session in memory, synchronizing `api_key` and `user_id`.
    pub fn set_session(&self, session: Option<Session>) {
        let mut w = self.state.write().unwrap_or_else(|e| e.into_inner());
        match session {
            Some(s) => {
                w.api_key = Some(s.api_key.clone());
                w.user_id = Some(s.user_id.clone());
                w.session = Some(s);
            }
            None => {
                w.api_key = None;
                w.user_id = None;
                w.session = None;
            }
        }
    }

    /// Retrieves a thread-safe clone of the current session from memory.
    ///
    /// If `state.session` is absent but both `api_key` and `user_id` are set,
    /// synthesizes a temporary [`Session`] from them.
    pub fn get_session(&self) -> Option<Session> {
        let r = self.state.read().unwrap_or_else(|e| e.into_inner());
        if let Some(session) = &r.session {
            return Some(session.clone());
        }
        if let (Some(key), Some(uid)) = (&r.api_key, &r.user_id) {
            return Some(Session::new(key.clone(), uid.clone()));
        }
        None
    }

    /// Attaches a persistent session storage provider ([`SessionStore`]).
    pub fn set_session_store(&self, store: Arc<dyn SessionStore>) {
        let mut w = self.state.write().unwrap_or_else(|e| e.into_inner());
        w.session_store = Some(store);
    }

    /// Returns the attached session storage provider, if configured.
    pub fn get_session_store(&self) -> Option<Arc<dyn SessionStore>> {
        let r = self.state.read().unwrap_or_else(|e| e.into_inner());
        r.session_store.clone()
    }

    /// Enables or disables automatic offset wall (`Too deep`) bypass via an ID cursor.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `enabled` — `true` to enable automatic offset reset, `false` to disable it ([bool]).
    #[cfg(feature = "experimental")]
    pub fn set_offset_bypass(&self, enabled: bool) {
        let mut w = self.state.write().unwrap_or_else(|e| e.into_inner());
        w.auto_offset_bypass = enabled;
    }

    /// Returns `true` if automatic offset wall bypass is enabled.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub fn is_offset_bypass_enabled(&self) -> bool {
        let r = self.state.read().unwrap_or_else(|e| e.into_inner());
        r.auto_offset_bypass
    }

    /// Sets the offset threshold (`offset_limit`) at which an ID-cursor reset is triggered.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `limit` — Offset threshold in items (defaults to [`DEFAULT_OFFSET_LIMIT`][crate::state::DEFAULT_OFFSET_LIMIT], [u32]).
    #[cfg(feature = "experimental")]
    pub fn set_offset_limit(&self, limit: u32) {
        let mut w = self.state.write().unwrap_or_else(|e| e.into_inner());
        w.offset_limit = limit;
    }

    /// Returns the current offset threshold (`offset_limit`) used for ID-based offset resets.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub fn offset_limit(&self) -> u32 {
        let r = self.state.read().unwrap_or_else(|e| e.into_inner());
        r.offset_limit
    }
}

#[async_trait]
impl ClientHook for GelbooruHook {
    type Error = MoonError;

    /// Injects authentication query parameters and forces JSON response format before sending a request.
    ///
    /// Retrieves the protected API key from state, exposes it only while appending to the URL,
    /// and adds the `json=1` query flag.
    ///
    /// # Arguments
    ///
    /// * `request` — Mutable request builder ([`RequestBuilder`]).
    ///
    /// # Returns
    ///
    /// The updated request builder with query parameters attached.
    ///
    /// # Errors
    ///
    /// In the current implementation this always returns [`Ok`] with the wrapped request;
    /// the [`MoonError`] signature is kept to satisfy the [`ClientHook`] contract.
    async fn pre_request(
        &self,
        mut request: RequestBuilder,
    ) -> Result<RequestBuilder, Self::Error> {
        let (key_opt, uid_opt) = {
            let r = self.state.read().unwrap_or_else(|e| e.into_inner());
            (r.api_key.clone(), r.user_id.clone())
        };

        // If a non-empty auth credential pair is present, attach it to the URL
        if let (Some(key), Some(uid)) = (key_opt, uid_opt)
            && !key.expose_secret().trim().is_empty()
            && !uid.trim().is_empty()
        {
            request = request.query(&[("api_key", key.expose_secret()), ("user_id", &uid)]);
        }

        // Automatically force JSON response format from the Gelbooru server
        request = request.query(&[("json", "1")]);

        Ok(request)
    }
}
