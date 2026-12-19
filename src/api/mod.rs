//! Main architectural routing for the Gelbooru API ([`ApiRoutes`][crate::api::ApiRoutes]).
//!
//! This module isolates the client's networking transport layer from application endpoints,
//! providing structured access to platform sections:
//! - [`posts`][crate::api::posts]: post search, lookup by ID, and cursor pagination ([`PostsRoutes`][crate::api::posts::PostsRoutes]);
//! - [`tags`][crate::api::tags]: tag metadata lookup and fast autocomplete ([`TagsRoutes`][crate::api::tags::TagsRoutes]);
//! - [`enums`][crate::api::enums]: system enums with `strict-schema` support;
//! - [`filters`][crate::api::filters]: fluent filter and search meta-tag builders.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### API Navigation
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::api::filters::PostFilters;
//!
//! # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
//! let posts = client.api().posts().get_list(PostFilters::new().with_limit(5)).await?;
//! let tags = client.api().tags().autocomplete("1girl", 5).await?;
//! println!("Posts: {}, tag suggestions: {}", posts.data.len(), tags.len());
//! # Ok(())
//! # }
//! ```

/// System enums for ratings, statuses, and sorting parameters ([`Rating`][enums::Rating], [`PostStatus`][enums::PostStatus]).
pub mod enums;
/// Filtering, pagination, and search meta-tag parameters ([`PostFilters`][filters::PostFilters], [`TagFilters`][filters::TagFilters], [`SearchTag`][filters::SearchTag]).
pub mod filters;
/// Endpoint router for posts and cursor pagination ([`PostsRoutes`]).
pub mod posts;
/// Endpoint router for tag metadata and autocomplete ([`TagsRoutes`]).
pub mod tags;

use self::posts::PostsRoutes;
use self::tags::TagsRoutes;
use crate::client::GelbooruClient;

/// Main router and coordinator for Gelbooru API sections.
///
/// Provides a unified entry point to the posts ([`ApiRoutes::posts`]) and tags ([`ApiRoutes::tags`])
/// routers. Cheaply cloned via the internal `Arc` of the networking core.
#[derive(Clone)]
pub struct ApiRoutes {
    /// Gelbooru client adapter with preconfigured networking core.
    client: GelbooruClient,
}

impl ApiRoutes {
    /// Creates a new instance of the main API router.
    ///
    /// # Arguments
    ///
    /// * `client` — Configured [`GelbooruClient`] instance.
    pub fn new(client: GelbooruClient) -> Self {
        Self { client }
    }

    /// Returns the endpoint router for working with posts ([`PostsRoutes`]).
    pub fn posts(&self) -> PostsRoutes {
        PostsRoutes::new(self.client.clone())
    }

    /// Returns the endpoint router for working with tags and autocomplete ([`TagsRoutes`]).
    pub fn tags(&self) -> TagsRoutes {
        TagsRoutes::new(self.client.clone())
    }
}
