//! Isolated error model for the `gelbooru_api_rs` library ([`GelbooruError`], [`Result`]).
//!
//! Combines transport-layer errors (timeouts, dropped connections),
//! JSON and XML deserialization failures, filesystem errors, and Gelbooru-specific
//! server responses (including hitting the `"Too deep"` pagination wall — [`GelbooruError::is_offset_wall`]).
//!
//! All human-readable error messages are dynamically formatted in the user's preferred language
//! via Project Fluent (i18n), falling back to English.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::error::{GelbooruError, Result};
//!
//! fn check_error(res: Result<()>) {
//!     if let Err(err) = res {
//!         if err.is_offset_wall() {
//!             eprintln!("Reached the Gelbooru offset wall!");
//!         } else {
//!             eprintln!("Error: {err}");
//!         }
//!     }
//! }
//! ```

use thiserror::Error;

/// Primary error type for the `gelbooru_api_rs` library.
///
/// Unifies network errors, JSON/XML parsing failures, I/O errors,
/// and Gelbooru imageboard API response status errors.
#[derive(Error, Debug)]
pub enum GelbooruError {
    /// Error originating in internal middleware layers.
    #[error("{}", crate::tr!("err-middleware", "error" => .0.to_string()))]
    Middleware(String),

    /// Transport-layer network error (DNS, timeout, connection reset).
    #[error("{}", crate::tr!("err-network", "error" => .0))]
    Network(String),

    /// JSON deserialization error for a Gelbooru server response ([`serde_json::Error`]).
    #[error("{}", crate::tr!("err-parse", "error" => .0.to_string()))]
    Parse(#[from] serde_json::Error),

    /// XML/text deserialization error or raw server response decoding failure.
    #[error("{}", crate::tr!("err-xml-parse", "error" => .0))]
    XmlParse(String),

    /// Serialization/deserialization error for internal XML structures ([`quick_xml::DeError`]).
    #[error("{}", crate::tr!("err-xml-serialize", "error" => .0.to_string()))]
    XmlSerialize(#[from] quick_xml::DeError),

    /// Low-level XML parser error ([`quick_xml::Error`]).
    #[error("{}", crate::tr!("err-xml-error", "error" => .0.to_string()))]
    XmlError(#[from] quick_xml::Error),

    /// Filesystem error (e.g., while saving downloaded images, animations, or videos; [`std::io::Error`]).
    #[error("{}", crate::tr!("err-io", "error" => .0.to_string()))]
    Io(#[from] std::io::Error),

    /// General Gelbooru API server error (HTTP status 4xx/5xx).
    #[error("{}", crate::tr!("err-gelbooru-api-error", "status" => status, "message" => message))]
    ApiError {
        /// HTTP status code returned by the server (e.g., `403`, `429`, `400`, [u16]).
        status: u16,
        /// Text content of the error message returned by the server ([String]).
        message: String,
    },

    /// The requested object, post, or tag was not found in the Gelbooru database (HTTP 404 or empty response).
    #[error("{}", crate::tr!("err-not-found"))]
    NotFound,

    /// Client configuration error or invalid local parameters.
    #[error("{}", crate::tr!("err-config", "error" => .0))]
    Config(String),

    /// Local or server-side client authentication error.
    #[error("{}", crate::tr!("err-unauthorized", "error" => .0))]
    Unauthorized(String),

    /// Transport- or protocol-layer error from the built-in MCP server.
    #[cfg(feature = "mcp")]
    #[error("{}", crate::tr!("err-mcp", "error" => .0))]
    Mcp(String),
}

impl GelbooruError {
    /// Returns `true` if the Gelbooru server rejected the request due to exceeding the pagination depth limit (offset wall).
    ///
    /// # Example
    ///
    /// ```rust
    /// use gelbooru_api_rs::GelbooruError;
    ///
    /// let err = GelbooruError::ApiError {
    ///     status: 400,
    ///     message: "GELBOORU_OFFSET_WALL_REACHED".to_string(),
    /// };
    /// assert!(err.is_offset_wall());
    /// ```
    pub fn is_offset_wall(&self) -> bool {
        matches!(
            self,
            GelbooruError::ApiError { status: 400, message }
                if message == "GELBOORU_OFFSET_WALL_REACHED"
        )
    }
}

/// Convenience alias for [`std::result::Result`] using [`GelbooruError`].
pub type Result<T> = std::result::Result<T, GelbooruError>;

// --- CONVERTER IMPLEMENTATIONS FOR MOONCLIENT CORE ---

impl From<moonclient::MoonError> for GelbooruError {
    /// Automatically converts generic [`MoonError`][moonclient::MoonError] core errors into [`GelbooruError`].
    ///
    /// Maps network failures, parser errors, status codes, and the Gelbooru-specific `"Too deep"`
    /// error (offset wall) into domain [`GelbooruError`] variants.
    fn from(err: moonclient::MoonError) -> Self {
        match err {
            moonclient::MoonError::Middleware(msg) => GelbooruError::Middleware(msg),
            moonclient::MoonError::Network(msg) => GelbooruError::Network(msg),
            moonclient::MoonError::Parse(msg) => GelbooruError::XmlParse(msg.to_string()),
            moonclient::MoonError::Io(e) => GelbooruError::Io(e),
            moonclient::MoonError::ApiValidation(errs) => GelbooruError::ApiError {
                status: 422,
                message: errs.to_string(),
            },
            moonclient::MoonError::ApiError { code, message } => GelbooruError::ApiError {
                status: code,
                message,
            },
            moonclient::MoonError::Config(msg) => GelbooruError::Config(msg),
            moonclient::MoonError::ResponseDecode { error_message, raw } => {
                // Intelligent inspection of Gelbooru response errors
                if raw.contains("Too deep") {
                    // Explicitly signal that the offset wall has been reached
                    GelbooruError::ApiError {
                        status: 400,
                        message: "GELBOORU_OFFSET_WALL_REACHED".to_string(),
                    }
                } else if raw.trim().is_empty() {
                    // Treat empty Gelbooru server responses as missing objects
                    GelbooruError::NotFound
                } else {
                    GelbooruError::XmlParse(crate::tr!(
                        "err-response-decode-raw",
                        "error" => error_message,
                        "raw" => raw
                    ))
                }
            }
            moonclient::MoonError::Unauthorized(msg) => GelbooruError::Unauthorized(msg),
            moonclient::MoonError::ValidationError(msg) => GelbooruError::ApiError {
                status: 422,
                message: msg,
            },
            moonclient::MoonError::Unknown => GelbooruError::NotFound,
        }
    }
}

impl From<crate::reqwest::Error> for GelbooruError {
    /// Automatically converts [`reqwest::Error`][crate::reqwest::Error] network errors into [`GelbooruError::Network`].
    fn from(err: crate::reqwest::Error) -> Self {
        GelbooruError::Network(err.to_string())
    }
}
