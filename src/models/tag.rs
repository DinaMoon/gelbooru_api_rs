//! Tag metadata and autocomplete models for the Gelbooru API ([`Tag`], [`AutocompleteResult`][crate::models::tag::AutocompleteResult]).
//!
//! Describes the data structures returned by the tag search (`s=tag&q=index`)
//! and fast search autocomplete (`page=autocomplete2`) endpoints.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::models::tag::{AutocompleteResult, Tag};
//!
//! let json = r#"{
//!   "id": 2349,
//!   "name": "1girl",
//!   "count": 5000000,
//!   "type": 0,
//!   "ambiguous": 0
//! }"#;
//!
//! let tag: Tag = serde_json::from_str(json).unwrap();
//! assert_eq!(tag.name, "1girl");
//!
//! let auto = AutocompleteResult {
//!     label: "1girl (5000000)".to_string(),
//!     value: "1girl".to_string(),
//!     r#type: "tag".to_string(),
//!     post_count: "5000000".to_string(),
//!     category: "general".to_string(),
//! };
//! assert_eq!(auto.value, "1girl");
//! ```

use crate::models::common::GelbooruEntity;
use serde::{Deserialize, Serialize};

/// Gelbooru tag metadata structure.
///
/// Returned inside [`GelbooruResponse<Tag>`][crate::models::common::GelbooruResponse]
/// by [`TagsRoutes::get_list`][crate::api::tags::TagsRoutes::get_list].
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Tag {
    /// Unique numeric tag identifier in the database ([u64]).
    pub id: u64,
    /// Canonical lowercase tag name with underscores ([String]).
    pub name: String,
    /// Number of active posts labeled with this tag ([u32]).
    pub count: u32,
    /// Tag category/type (`0` = general, `1` = artist, `3` = copyright, `4` = character, `5` = metadata; [u8]).
    #[serde(rename = "type")]
    pub tag_type: u8,
    /// Ambiguity flag (`0` = unambiguous, `1` = ambiguous; [u8]).
    pub ambiguous: u8,
}

impl GelbooruEntity for Tag {
    /// Returns the root XML element name for a tag list (`"tags"`).
    fn root_element_name() -> &'static str {
        "tags"
    }

    /// Returns the child element name for a tag (`"tag"`).
    fn child_element_name() -> &'static str {
        "tag"
    }
}

/// Fast tag autocomplete result (dedicated `page=autocomplete2` endpoint).
///
/// Does not use the standard [`GelbooruResponse`][crate::models::common::GelbooruResponse] wrapper
/// and is returned directly as a [`Vec<AutocompleteResult>`][Vec] array.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct AutocompleteResult {
    /// Display label for the suggestion (usually includes tag name and post count, [String]).
    pub label: String,
    /// Exact tag value to insert into a search query ([String]).
    pub value: String,
    /// System suggestion type (usually `"tag"`, [String]).
    pub r#type: String,
    /// Number of posts matching this tag as a string ([String]).
    pub post_count: String,
    /// Tag category name (e.g., `"general"`, `"character"`, `"copyright"`, [String]).
    pub category: String,
}
