//! Data models and serialization/deserialization structures for the Gelbooru API ([`Post`][crate::models::Post], [`Tag`][crate::models::Tag], [`GelbooruResponse`][crate::models::common::GelbooruResponse]).
//!
//! Groups strongly typed DTO structures for posts, tags, autocomplete results,
//! and the generic [`GelbooruResponse`][crate::models::common::GelbooruResponse] wrapper
//! with bidirectional JSON and XML serialization support.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::models::{Post, Tag};
//!
//! let post = Post::default();
//! assert_eq!(post.id, 0);
//!
//! let tag = Tag::default();
//! assert_eq!(tag.count, 0);
//! ```

/// Generic response containers, pagination attributes, and XML views ([`GelbooruResponse`][common::GelbooruResponse], [`PaginationAttributes`][common::PaginationAttributes]).
pub mod common;
/// Post model containing media URLs, timestamps, flags, and tags ([`Post`]).
pub mod post;
/// Tag metadata and autocomplete result models ([`Tag`], [`AutocompleteResult`][tag::AutocompleteResult]).
pub mod tag;

/// Re-export of the primary post model ([`Post`]).
pub use post::Post;
/// Re-export of the primary tag metadata model ([`Tag`]).
pub use tag::Tag;
