//! Media post model for the Gelbooru API ([`Post`]).
//!
//! Contains a strongly typed representation of an imageboard post: identifiers, dimensions,
//! MD5 hash, content age rating ([`Rating`][crate::api::enums::Rating]), moderation status ([`PostStatus`][crate::api::enums::PostStatus]),
//! timestamps (`created_at` preserving [`FixedOffset`][chrono::FixedOffset], `change` as [`DateTime<Utc>`][chrono::DateTime]),
//! tag lists, and URLs for original/preview/sample assets.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::models::Post;
//!
//! let json = r#"{
//!   "id": 12582330,
//!   "score": 31,
//!   "width": 4093,
//!   "height": 2894,
//!   "md5": "d87cb40c9d9aa4a592970ffaf026e521",
//!   "directory": "d8/7c",
//!   "image": "d87cb40c9d9aa4a592970ffaf026e521.jpg",
//!   "rating": "sensitive",
//!   "change": 1757088041,
//!   "tags": "1girl solo",
//!   "has_notes": "false",
//!   "has_comments": "false",
//!   "has_children": "false",
//!   "file_url": "https://img2.gelbooru.com/images/d8/7c/d87cb40c9d9aa4a592970ffaf026e521.jpg",
//!   "status": "active",
//!   "post_locked": 0
//! }"#;
//!
//! let post: Post = serde_json::from_str(json).unwrap();
//! assert_eq!(post.id, 12582330);
//! assert_eq!(post.tags, vec!["1girl", "solo"]);
//! ```

use crate::api::enums::{PostStatus, Rating};
use crate::models::common::GelbooruEntity;
use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Primary struct representing an image, animation, or video post on Gelbooru.
///
/// All non-standard server encodings (string booleans `"true"`/`"false"`, integer `post_locked` `0`/`1`,
/// space-separated tag lists, and date strings like `"Fri Sep 05 11:00:40 -0500 2025"`)
/// are transparently converted with 100% Fidelity Round-Trip reversibility.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(rename_all = "snake_case")] // XML/JSON field names use snake_case (preview_height, etc.)
pub struct Post {
    /// 1. Unique numeric identifier of the post in the Gelbooru database ([u64]).
    pub id: u64,

    /// 2. Post creation date and time preserving the original timezone offset ([Option]\<[`DateTime`]\<[`FixedOffset`]\>\>).
    ///
    /// Deserialization supports both Gelbooru's native format (`"Mon Dec 22 13:30:49 -0600 2025"`)
    /// and standard RFC 3339. Serialization restores the exact Gelbooru format.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_gelbooru_date",
        serialize_with = "serialize_gelbooru_date"
    )]
    pub created_at: Option<DateTime<FixedOffset>>,

    /// 3. Current user score of the post ([i32]).
    pub score: i32,

    /// 4. Width of the original image/video in pixels ([u32]).
    pub width: u32,
    /// 5. Height of the original image/video in pixels ([u32]).
    pub height: u32,

    /// 6. MD5 hash of the original file (mapped from `"md5"` in JSON, [String]).
    #[serde(rename = "md5")]
    pub hash: String,

    /// 7. Relative storage directory on the CDN servers (e.g., `"d8/7c"`, [String]).
    pub directory: String,

    /// 8. Original filename including extension (e.g., `"d87cb40c9d9aa4a592970ffaf026e521.jpg"`, [String]).
    pub image: String,

    /// 9. Content age rating ([`Rating`]).
    pub rating: Rating,

    /// 10. Original source URL or attribution text ([Option]\<[String]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,

    /// 11. Timestamp of the last metadata update ([`DateTime`]\<[`Utc`]\>).
    ///
    /// Deserialized from a Unix timestamp ([i64]) and serialized back to a Unix timestamp ([i64])
    /// to match Gelbooru JSON/XML responses (`<change>1765...</change>`).
    #[serde(
        default,
        deserialize_with = "deserialize_timestamp_opt",
        serialize_with = "serialize_timestamp"
    )]
    pub change: DateTime<Utc>,

    /// 12. Username of the uploader ([Option]\<[String]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,

    /// 13. Numeric user ID of the uploader ([Option]\<[u64]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator_id: Option<u64>,

    /// 14. Parent post ID if this post is a child post ([Option]\<[u64]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<u64>,

    /// 15. Sample availability flag (`1` = has sample, `0` = none, [Option]\<[u32]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<u32>,

    /// 16. Thumbnail height in pixels ([Option]\<[u32]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_height: Option<u32>,
    /// 17. Thumbnail width in pixels ([Option]\<[u32]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_width: Option<u32>,

    /// 18. List of post tags ([Vec]\<[String]\>).
    ///
    /// Transmitted in JSON/XML as a space-separated string (`"tag1 tag2"`),
    /// automatically parsed into a vector and joined back on serialization
    /// (avoiding nested XML `<tags>` nodes).
    #[serde(
        deserialize_with = "deserialize_tags",
        serialize_with = "serialize_tags_to_string"
    )]
    pub tags: Vec<String>,

    /// 19. Optional post title ([Option]\<[String]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,

    /// 20. Whether the image has text notes ([bool]).
    #[serde(
        default,
        deserialize_with = "deserialize_bool_str",
        serialize_with = "serialize_bool_str"
    )]
    pub has_notes: bool,
    /// 21. Whether the post has comments ([bool]).
    #[serde(
        default,
        deserialize_with = "deserialize_bool_str",
        serialize_with = "serialize_bool_str"
    )]
    pub has_comments: bool,
    /// 22. Whether a resized sample image exists ([bool]).
    #[serde(
        default,
        skip_serializing_if = "std::ops::Not::not",
        deserialize_with = "deserialize_bool_str",
        serialize_with = "serialize_bool_str"
    )]
    pub has_sample: bool,

    /// 23. Direct URL to download the original file ([String]).
    pub file_url: String,

    /// 24. URL to the thumbnail image ([Option]\<[String]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_url: Option<String>,

    /// 25. URL to the resized sample image ([Option]\<[String]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_url: Option<String>,

    /// 26. Sample height in pixels ([Option]\<[u32]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_height: Option<u32>,
    /// 27. Sample width in pixels ([Option]\<[u32]\>).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_width: Option<u32>,

    /// 28. Current moderation status of the post ([`PostStatus`]).
    pub status: PostStatus,

    /// 29. Whether editing/deletion of the post is locked ([bool]).
    ///
    /// Transmitted in JSON/XML as `"post_locked"` with integer values (`0` or `1`),
    /// preserving `<post_locked>0</post_locked>` during XML export.
    #[serde(
        default,
        rename = "post_locked",
        deserialize_with = "deserialize_bool_int",
        serialize_with = "serialize_bool_int"
    )]
    pub locked: bool,

    /// 30. Whether child posts reference this post via `parent_id` ([bool]).
    #[serde(
        default,
        deserialize_with = "deserialize_bool_str",
        serialize_with = "serialize_bool_str"
    )]
    pub has_children: bool,
}

// --- Trait implementation for XML export ---
impl GelbooruEntity for Post {
    /// Returns the root XML element name for a post list (`"posts"`).
    fn root_element_name() -> &'static str {
        "posts"
    }

    /// Returns the child element name for a post (`"post"`).
    fn child_element_name() -> &'static str {
        "post"
    }
}

// --- Deserialization helpers (JSON -> Struct) ---

/// Deserializes a post creation date from Gelbooru format (`"Mon Dec 22 13:30:49 -0600 2025"`) or RFC 3339.
fn deserialize_gelbooru_date<'de, D>(
    deserializer: D,
) -> Result<Option<DateTime<FixedOffset>>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: Option<String> = Deserialize::deserialize(deserializer)?;
    match s {
        Some(val) => DateTime::parse_from_rfc3339(&val)
            .map(Some)
            .or_else(|_| {
                // Format: "Mon Dec 22 13:30:49 -0600 2025"
                DateTime::parse_from_str(&val, "%a %b %e %H:%M:%S %z %Y").map(Some)
            })
            .map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}

/// Deserializes a modification timestamp from an integer Unix timestamp ([i64]).
fn deserialize_timestamp_opt<'de, D>(deserializer: D) -> Result<DateTime<Utc>, D::Error>
where
    D: Deserializer<'de>,
{
    let ts: i64 = Deserialize::deserialize(deserializer)?;
    DateTime::from_timestamp(ts, 0).ok_or_else(|| {
        serde::de::Error::custom(crate::tr!(
            "gelbooru-model-invalid-timestamp",
            "timestamp" => ts
        ))
    })
}

/// Deserializes a space-separated string of tags into [`Vec`]\<[String]\>.
fn deserialize_tags<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: String = Deserialize::deserialize(deserializer)?;
    // Skip empty segments in case of double spaces
    Ok(s.split_whitespace().map(|t| t.to_string()).collect())
}

/// Deserializes a boolean flag from a string (`"true"`/`"false"`) or native JSON boolean.
fn deserialize_bool_str<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum BoolOrStr {
        Bool(bool),
        Str(String),
    }

    match BoolOrStr::deserialize(deserializer)? {
        BoolOrStr::Bool(b) => Ok(b),
        BoolOrStr::Str(s) => Ok(s.eq_ignore_ascii_case("true")),
    }
}

/// Deserializes an integer flag (`0`/`1`) into [`bool`].
fn deserialize_bool_int<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let val: u32 = Deserialize::deserialize(deserializer)?;
    Ok(val != 0)
}

// --- Serialization helpers (Struct -> XML/JSON) ---

/// Serializes an optional date back into Gelbooru's native format (`"%a %b %d %H:%M:%S %z %Y"`).
fn serialize_gelbooru_date<S>(
    date: &Option<DateTime<FixedOffset>>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match date {
        Some(dt) => {
            let formatted = dt.format("%a %b %d %H:%M:%S %z %Y").to_string();
            serializer.serialize_str(&formatted)
        }
        None => serializer.serialize_none(),
    }
}

/// Converts [`DateTime`]\<[`Utc`]\> back into a Unix timestamp ([i64]).
fn serialize_timestamp<S>(date: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_i64(date.timestamp())
}

/// Joins the tag vector back into a space-separated string.
fn serialize_tags_to_string<S>(tags: &[String], serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let joined = tags.join(" ");
    serializer.serialize_str(&joined)
}

/// Serializes [`bool`] back into Gelbooru's string format (`"true"` or `"false"`).
fn serialize_bool_str<S>(val: &bool, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(if *val { "true" } else { "false" })
}

/// Converts [`bool`] back into `0` or `1`.
fn serialize_bool_int<S>(val: &bool, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_u8(if *val { 1 } else { 0 })
}
