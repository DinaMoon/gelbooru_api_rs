//! Authentication state, session models, and storage abstractions (`Session`, `SessionStore`, `FileSessionStore`, `GelbooruState`).
//!
//! This module stores protected user credentials ([`SecretString`][secrecy::SecretString]),
//! thread-safe parameters for the [`GelbooruHook`][crate::hooks::GelbooruHook] interceptor,
//! and a trait-based layer for persisting sessions in `.session` files across different
//! Booru-compatible services (Gelbooru, Rule34, Safebooru, etc.).
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::state::{FileSessionStore, GelbooruState, Session, SessionStore};
//!
//! let state = GelbooruState::default();
//! assert!(state.api_key.is_none());
//! assert!(state.user_id.is_none());
//!
//! let session = Session::new("my_api_key", "12345")
//!     .with_base_url("https://gelbooru.com/")
//!     .with_label("gelbooru");
//! assert!(session.is_valid());
//!
//! let store = FileSessionStore::new("gelbooru.session");
//! assert!(!store.is_valid());
//! ```

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde::ser::SerializeStruct;
use subtle::ConstantTimeEq;

use crate::error::Result;

/// Counter for generating unique temporary filenames during atomic session writes.
static SESSION_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Maximum safe offset (`offset = pid * limit`) allowed by the Gelbooru API without returning `"Too deep"` ([u32]).
///
/// The main Gelbooru server permits `offset <= 1_000` (e.g., `pid = 10` at `limit = 100`)
/// and rejects requests with `offset > 1_000`. For custom mirrors with a different threshold,
/// override it via [`GelbooruClientBuilder::with_offset_limit`][crate::GelbooruClientBuilder::with_offset_limit]
/// or [`GelbooruClient::set_offset_limit`][crate::GelbooruClient::set_offset_limit].
///
/// 🧪 **Available only when the `experimental` feature is enabled!**
#[cfg(feature = "experimental")]
pub const DEFAULT_OFFSET_LIMIT: u32 = 1_000;

/// User authentication session for a Booru-compatible platform.
///
/// Stores the protected `api_key`, `user_id`, optional mirror `base_url`,
/// user-defined profile `label`, and creation timestamp (`created_at`).
/// Used by [`SessionManager`][crate::client::SessionManager] to persist credentials
/// in `.session` files and quickly switch between different Booru instances.
///
/// The secret key is wrapped in [`SecretString`] to prevent accidental leaks in `Debug` output and logs.
#[derive(Debug, Clone, Deserialize)]
pub struct Session {
    /// Personal user API key wrapped in [`SecretString`].
    #[serde(alias = "apiKey")]
    pub api_key: SecretString,

    /// User identifier (User ID).
    #[serde(alias = "userId")]
    pub user_id: String,

    /// Base URL of the Booru service associated with this session (e.g., `"https://api.rule34.xxx/"`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "baseUrl"
    )]
    pub base_url: Option<String>,

    /// Optional human-readable profile label for the session (e.g., `"gelbooru"` or `"rule34"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,

    /// Creation or last update time of the session in Unix timestamp seconds.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "createdAt"
    )]
    pub created_at: Option<u64>,
}

impl Session {
    /// Creates a new session with the given `api_key` and `user_id`.
    ///
    /// Automatically sets `created_at` to the current Unix timestamp.
    pub fn new(api_key: impl Into<SecretString>, user_id: impl Into<String>) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Self {
            api_key: api_key.into(),
            user_id: user_id.into(),
            base_url: None,
            label: None,
            created_at: Some(now),
        }
    }

    /// Associates a Booru instance base URL with the session (builder method).
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Assigns a human-readable profile label to the session (builder method).
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Explicitly sets the session creation timestamp in Unix seconds (builder method).
    pub fn with_created_at(mut self, created_at: u64) -> Self {
        self.created_at = Some(created_at);
        self
    }

    /// Returns `true` if both `api_key` and `user_id` are non-empty (after trimming whitespace).
    pub fn is_valid(&self) -> bool {
        !self.api_key.expose_secret().trim().is_empty() && !self.user_id.trim().is_empty()
    }

    /// Returns a safe masked representation of `api_key` for logs and diagnostics.
    ///
    /// For keys longer than 8 characters, keeps the first 8 characters followed by `"..."`;
    /// otherwise returns `"***"`. Handles arbitrary UTF-8 characters safely.
    pub fn masked_api_key(&self) -> String {
        let raw = self.api_key.expose_secret();
        let mut chars = raw.chars();
        let prefix: String = chars.by_ref().take(8).collect();
        if chars.next().is_some() {
            format!("{prefix}...")
        } else {
            "***".to_string()
        }
    }
}

impl PartialEq for Session {
    /// Compares two sessions using constant-time equality for `api_key` to prevent timing attacks.
    fn eq(&self, other: &Self) -> bool {
        let public_match = self.user_id == other.user_id
            && self.base_url == other.base_url
            && self.label == other.label
            && self.created_at == other.created_at;

        let key_a = self.api_key.expose_secret().as_bytes();
        let key_b = other.api_key.expose_secret().as_bytes();
        let key_match: bool = key_a.ct_eq(key_b).into();

        public_match && key_match
    }
}

impl Eq for Session {}

impl serde::Serialize for Session {
    /// Serializes the session for storage, exposing `api_key` in a controlled manner.
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let field_count = 2
            + usize::from(self.base_url.is_some())
            + usize::from(self.label.is_some())
            + usize::from(self.created_at.is_some());

        let mut state = serializer.serialize_struct("Session", field_count)?;
        state.serialize_field("api_key", self.api_key.expose_secret())?;
        state.serialize_field("user_id", &self.user_id)?;
        if let Some(base_url) = &self.base_url {
            state.serialize_field("base_url", base_url)?;
        }
        if let Some(label) = &self.label {
            state.serialize_field("label", label)?;
        }
        if let Some(created_at) = &self.created_at {
            state.serialize_field("created_at", created_at)?;
        }
        state.end()
    }
}

/// Abstract interface for persistent storage and serialization of authentication sessions.
///
/// Allows plugging in arbitrary credential storage backends (`.session` files on disk,
/// SQL databases, Redis, encrypted vaults).
///
/// Implementations must be thread-safe ([`Send`] + [`Sync`]).
pub trait SessionStore: Send + Sync {
    /// Loads a saved session from the store.
    ///
    /// Returns `Ok(Some(Session))` if found and successfully read, `Ok(None)` if empty,
    /// or an error on read/deserialization failure.
    fn load(&self) -> Result<Option<Session>>;

    /// Persists the given session into storage.
    fn save(&self, session: &Session) -> Result<()>;

    /// Checks whether the store contains saved session data.
    fn is_valid(&self) -> bool;

    /// Completely removes the session from storage (clears authentication).
    fn clear(&self) -> Result<()>;
}

/// Default session store implementation backed by a local `.session` JSON file on disk.
///
/// Formats the session as pretty-printed JSON, automatically creates missing parent
/// directories, and performs atomic writes via a temporary file.
/// On Unix systems, sets file permissions to `0o600` (owner read/write only).
#[derive(Debug, Clone)]
pub struct FileSessionStore {
    /// Local path to the persisted session file ([`PathBuf`]).
    path: PathBuf,
}

impl FileSessionStore {
    /// Creates a new disk-backed session store at the specified path.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Returns a reference to the local session file path ([`Path`]).
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl SessionStore for FileSessionStore {
    fn load(&self) -> Result<Option<Session>> {
        if !self.path.exists() {
            return Ok(None);
        }
        let content = std::fs::read_to_string(&self.path)?;
        let session: Session = serde_json::from_str(&content)?;
        Ok(Some(session))
    }

    fn save(&self, session: &Session) -> Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
            && !parent.exists()
        {
            std::fs::create_dir_all(parent)?;
        }

        let json_str = serde_json::to_string_pretty(session)?;

        // Atomic write via a unique temporary file in the same directory
        let seq = SESSION_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let file_name = self
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("session");
        let tmp_name = format!(".{file_name}.{}.{seq}.tmp", std::process::id());
        let tmp_path = match self.path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join(tmp_name),
            _ => PathBuf::from(tmp_name),
        };

        let write_result = (|| -> std::io::Result<()> {
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file = opts.open(&tmp_path)?;
            file.write_all(json_str.as_bytes())?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&tmp_path, &self.path)?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err.into());
        }

        log::info!(
            "{}",
            crate::tr!("gelbooru-session-saved-to-disk", "path" => self.path.display().to_string())
        );
        Ok(())
    }

    fn is_valid(&self) -> bool {
        self.path.is_file()
    }

    fn clear(&self) -> Result<()> {
        if self.path.exists() {
            std::fs::remove_file(&self.path)?;
            log::info!(
                "{}",
                crate::tr!("gelbooru-session-deleted-from-disk", "path" => self.path.display().to_string())
            );
        }
        Ok(())
    }
}

/// Internal mutable state of the Gelbooru client.
///
/// Encapsulates the protected API key ([`SecretString`]), user ID,
/// active [`Session`], attached [`SessionStore`], and (when the `experimental` feature
/// is enabled) automatic ID-cursor offset reset parameters.
#[derive(Clone)]
pub struct GelbooruState {
    /// Protected user API key ([Option]\<[`SecretString`]\>).
    pub api_key: Option<SecretString>,
    /// Unique user identifier (User ID, [Option]\<[String]\>).
    pub user_id: Option<String>,
    /// Active in-memory authentication session ([Option]\<[`Session`]\>).
    pub session: Option<Session>,
    /// Attached persistent session storage provider ([Option]\<[`Arc`]\<dyn [`SessionStore`]\>\>).
    pub session_store: Option<Arc<dyn SessionStore>>,
    /// Flag enabling automatic pagination wall (`Too deep`) bypass via ID cursor (`id:<` / `id:>`).
    ///
    /// Enabled by default (`true`).
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub auto_offset_bypass: bool,
    /// Item offset threshold (`pid * limit`) after which ID-based offset reset activates.
    ///
    /// Defaults to [`DEFAULT_OFFSET_LIMIT`] (`1_000`).
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub offset_limit: u32,
}

impl std::fmt::Debug for GelbooruState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = f.debug_struct("GelbooruState");
        s.field("api_key", &self.api_key)
            .field("user_id", &self.user_id)
            .field("session", &self.session)
            .field(
                "session_store",
                &self.session_store.as_ref().map(|_| "<SessionStore>"),
            );
        #[cfg(feature = "experimental")]
        {
            s.field("auto_offset_bypass", &self.auto_offset_bypass)
                .field("offset_limit", &self.offset_limit);
        }
        s.finish()
    }
}

impl Default for GelbooruState {
    /// Creates the default client state with offset wall bypass enabled (when `experimental` is active).
    fn default() -> Self {
        Self {
            api_key: None,
            user_id: None,
            session: None,
            session_store: None,
            #[cfg(feature = "experimental")]
            auto_offset_bypass: true,
            #[cfg(feature = "experimental")]
            offset_limit: DEFAULT_OFFSET_LIMIT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::GelbooruError;

    fn unique_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "gelbooru_state_test_{label}_{}_{seq}",
            std::process::id()
        ))
    }

    #[test]
    fn unit_session_serde_redaction_and_equality() {
        let session = Session::new("super_secret_key_123456", "98765")
            .with_base_url("https://api.rule34.xxx/")
            .with_label("rule34")
            .with_created_at(1_700_000_000);

        assert!(session.is_valid());
        assert_eq!(session.masked_api_key(), "super_se...");

        let debug_str = format!("{session:?}");
        assert!(
            !debug_str.contains("super_secret_key_123456"),
            "Debug must not expose api_key: {debug_str}"
        );

        let state = GelbooruState {
            api_key: Some(session.api_key.clone()),
            user_id: Some(session.user_id.clone()),
            session: Some(session.clone()),
            session_store: Some(Arc::new(FileSessionStore::new("dummy.session"))),
            ..GelbooruState::default()
        };
        let state_debug = format!("{state:?}");
        assert!(!state_debug.contains("super_secret_key_123456"));
        assert!(state_debug.contains("<SessionStore>"));

        let json_str = serde_json::to_string_pretty(&session).unwrap();
        let parsed: Session = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed, session);

        // CamelCase + minimal JSON without optional fields
        let camel_json = r#"{"apiKey":"short","userId":"42"}"#;
        let minimal: Session = serde_json::from_str(camel_json).unwrap();
        assert!(minimal.is_valid());
        assert_eq!(minimal.masked_api_key(), "***");
        assert_eq!(minimal.base_url, None);
        assert_eq!(minimal.label, None);
        assert_eq!(minimal.created_at, None);

        let reserialized: serde_json::Value = serde_json::to_value(&minimal).unwrap();
        assert!(reserialized.get("base_url").is_none());
        assert!(reserialized.get("label").is_none());
        assert!(reserialized.get("created_at").is_none());

        // UTF-8 safe masking (multi-byte characters)
        let utf8_session = Session::new("αβγδεζηθικλμ", "1");
        assert_eq!(utf8_session.masked_api_key(), "αβγδεζηθ...");

        // Empty or whitespace-only values are invalid
        assert!(!Session::new("   ", "123").is_valid());
        assert!(!Session::new("key", "  ").is_valid());

        // Constant-time comparison distinguishes keys
        let other = Session::new("super_secret_key_999999", "98765")
            .with_base_url("https://api.rule34.xxx/")
            .with_label("rule34")
            .with_created_at(1_700_000_000);
        assert_ne!(session, other);
    }

    #[test]
    fn unit_file_session_store_lifecycle_and_edge_cases() {
        let dir = unique_temp_dir("lifecycle");
        let path = dir.join("nested").join("booru.session");
        let store = FileSessionStore::new(&path);

        assert_eq!(store.path(), path.as_path());
        assert!(!store.is_valid());
        assert_eq!(store.load().unwrap(), None);

        let s1 = Session::new("secret_one_12345", "111")
            .with_base_url("https://gelbooru.com/")
            .with_label("main")
            .with_created_at(1_700_000_100);
        store.save(&s1).unwrap();
        assert!(store.is_valid());
        assert_eq!(store.load().unwrap(), Some(s1));

        // Overwriting must not leave .tmp files behind
        let s2 = Session::new("secret_two_67890", "222")
            .with_base_url("https://api.rule34.xxx/")
            .with_label("alt")
            .with_created_at(1_700_000_200);
        store.save(&s2).unwrap();
        assert_eq!(store.load().unwrap(), Some(s2));

        let leftover_tmps: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover_tmps.is_empty());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Malformed JSON returns a Parse error
        std::fs::write(&path, "{not valid json").unwrap();
        assert!(matches!(store.load(), Err(GelbooruError::Parse(_))));

        // Idempotent clear
        store.clear().unwrap();
        assert!(!store.is_valid());
        store.clear().unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unit_file_session_store_bare_filename() {
        struct CleanupGuard(PathBuf);
        impl Drop for CleanupGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }

        let bare_name = format!(".gelbooru_bare_unit_{}.session", std::process::id());
        let _guard = CleanupGuard(PathBuf::from(&bare_name));
        let store = FileSessionStore::new(&bare_name);

        let session = Session::new("bare_secret_key", "555").with_created_at(1_700_000_300);
        store.save(&session).unwrap();
        assert!(store.is_valid());
        assert_eq!(store.load().unwrap(), Some(session));
        store.clear().unwrap();
        assert!(!store.is_valid());
    }
}
