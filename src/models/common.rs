//! Generic response containers and XML export for the Gelbooru API ([`GelbooruResponse`][crate::models::common::GelbooruResponse], [`PaginationAttributes`][crate::models::common::PaginationAttributes], [`GelbooruEntity`][crate::models::common::GelbooruEntity], [`GelbooruXmlView`][crate::models::common::GelbooruXmlView]).
//!
//! Provides the standardized [`GelbooruResponse`][crate::models::common::GelbooruResponse] wrapper
//! combining pagination metadata ([`PaginationAttributes`][crate::models::common::PaginationAttributes]) and a list of domain entities ([`Vec`]`<T>`).
//! Supports 100% reversible JSON serialization (preserving canonical key names `"post"` / `"tag"`
//! via the [`GelbooruEntity`][crate::models::common::GelbooruEntity] trait) and formatted XML export via [`GelbooruResponse::to_xml`][crate::models::common::GelbooruResponse::to_xml].
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::models::common::{GelbooruResponse, PaginationAttributes};
//! use gelbooru_api_rs::models::Post;
//!
//! let resp = GelbooruResponse {
//!     attributes: PaginationAttributes {
//!         limit: 100,
//!         offset: 0,
//!         count: 0,
//!     },
//!     data: Vec::<Post>::new(),
//! };
//!
//! let xml = resp.to_xml().to_string();
//! assert!(xml.contains("<posts"));
//! ```

use serde::{Deserialize, Serialize, Serializer, ser::SerializeStruct};
use std::fmt;

/// Pagination metadata for a Gelbooru API response.
///
/// Usually returned as attributes on the root tag (XML) or inside `"@attributes"` (JSON).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct PaginationAttributes {
    /// Requested or server-applied maximum number of items per page ([u32]).
    pub limit: u32,
    /// Current item offset (`pid * limit`, [u32]).
    pub offset: u32,
    /// Total number of matching items in the database ([u32]).
    pub count: u32,
}

/// Trait for Gelbooru entities defining canonical root and child element names.
///
/// Used both for generating valid XML via [`GelbooruXmlView`] and for exact
/// round-trip JSON serialization of [`GelbooruResponse`].
pub trait GelbooruEntity {
    /// Returns the root XML element name (e.g., `"posts"` or `"tags"`).
    fn root_element_name() -> &'static str;

    /// Returns the child item element name in XML and JSON (e.g., `"post"` or `"tag"`).
    fn child_element_name() -> &'static str;
}

/// Generic container for Gelbooru API list responses.
///
/// Supports bidirectional serialization:
/// - **JSON:** deserializes `{"@attributes": ..., "post": [...]}` or `{"@attributes": ..., "tag": [...]}`
///   and restores the exact key name from [`GelbooruEntity::child_element_name`] when serialized back;
/// - **XML:** converts into a formatted XML document via [`GelbooruResponse::to_xml`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GelbooruResponse<T> {
    /// Response pagination metadata ([`PaginationAttributes`]).
    #[serde(rename = "@attributes")]
    pub attributes: PaginationAttributes,

    /// Collection of returned items ([`Vec<T>`][Vec] — posts, tags, or comments).
    #[serde(
        alias = "post",
        alias = "tag",
        alias = "comment",
        rename = "post",
        default
    )]
    pub data: Vec<T>,
}

impl<T> Serialize for GelbooruResponse<T>
where
    T: Serialize + GelbooruEntity,
{
    /// Serializes the container to JSON preserving the canonical entity array key
    /// ([`GelbooruEntity::child_element_name`]) and omitting empty collections like the Gelbooru server does.
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let field_count = if self.data.is_empty() { 1 } else { 2 };
        let mut state = serializer.serialize_struct("GelbooruResponse", field_count)?;
        state.serialize_field("@attributes", &self.attributes)?;
        if !self.data.is_empty() {
            state.serialize_field(T::child_element_name(), &self.data)?;
        }
        state.end()
    }
}

impl<T> fmt::Display for GelbooruResponse<T>
where
    T: Serialize + GelbooruEntity,
{
    /// Formats the response as human-readable pretty-printed JSON.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let json = serde_json::to_string_pretty(self).map_err(|_| fmt::Error)?;
        write!(f, "{}", json)
    }
}

// --- Public XML View ---

/// Specialized view of [`GelbooruResponse`] for XML serialization.
///
/// Completely free of lifetimes (`'a`) and `'static`-compatible.
#[derive(Debug, Clone)]
pub struct GelbooruXmlView<T> {
    /// Pagination attributes for the root XML tag ([`PaginationAttributes`]).
    pub attrs: PaginationAttributes,
    /// List of child elements to serialize ([`Vec<T>`][Vec]).
    pub data: Vec<T>,
}

// Implement Serialize for the lifetime-free view
impl<T> Serialize for GelbooruXmlView<T>
where
    T: Serialize + GelbooruEntity,
{
    /// Serializes the view into an XML structure with root [`GelbooruEntity::root_element_name`]
    /// and child nodes [`GelbooruEntity::child_element_name`].
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // 4 fields: 3 attributes (limit, offset, count) + 1 array field (data)
        let mut state = serializer.serialize_struct(T::root_element_name(), 4)?;

        // Fields prefixed with @ are emitted as XML tag attributes by quick-xml
        state.serialize_field("@limit", &self.attrs.limit)?;
        state.serialize_field("@offset", &self.attrs.offset)?;
        state.serialize_field("@count", &self.attrs.count)?;

        // Child element name comes from the trait (post/tag)
        state.serialize_field(T::child_element_name(), &self.data)?;

        state.end()
    }
}

impl<T> fmt::Display for GelbooruXmlView<T>
where
    T: Serialize + GelbooruEntity,
{
    /// Serializes the view into a formatted XML string with 2-space indentation.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buffer = String::new();
        let mut serializer = quick_xml::se::Serializer::new(&mut buffer);
        serializer.indent(' ', 2); // Pretty indentation by default for Display

        // Return a formatting error if string serialization fails
        self.serialize(serializer).map_err(|_| fmt::Error)?;

        write!(f, "{}", buffer)
    }
}

impl<T> GelbooruResponse<T>
where
    T: Serialize + GelbooruEntity + Clone, // Constrain the trait with Clone
{
    /// Returns an XML view ([`GelbooruXmlView`]) ready for XML generation.
    ///
    /// The returned object implements [`Display`][fmt::Display] (automatic string conversion)
    /// and [`Serialize`] (for manual control via [`quick_xml`]).
    ///
    /// # Example
    ///
    /// ```rust
    /// use gelbooru_api_rs::models::common::{GelbooruResponse, PaginationAttributes};
    /// use gelbooru_api_rs::models::Tag;
    ///
    /// let resp = GelbooruResponse {
    ///     attributes: PaginationAttributes { limit: 10, offset: 0, count: 1 },
    ///     data: vec![Tag::default()],
    /// };
    /// let xml_str = resp.to_xml().to_string();
    /// assert!(xml_str.contains("<tags limit=\"10\""));
    /// ```
    pub fn to_xml(&self) -> GelbooruXmlView<T> {
        GelbooruXmlView {
            attrs: self.attributes.clone(),
            data: self.data.clone(),
        }
    }
}
