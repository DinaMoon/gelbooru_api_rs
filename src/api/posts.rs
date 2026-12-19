//! Module for interacting with Gelbooru API posts ([`PostsRoutes`]).
//!
//! Provides type-safe methods for searching posts with filters, fetching a specific
//! post by numeric ID, and (when the `experimental` feature is enabled) automatically bypassing
//! the Gelbooru offset wall (`Too deep` when `offset > 1_000`) via ID cursor pagination
#![cfg_attr(
    feature = "experimental",
    doc = "(`id:<` / `id:>`) and the sequential [`PostPaginator`][crate::api::posts::PostPaginator]."
)]
#![cfg_attr(
    not(feature = "experimental"),
    doc = "(`id:<` / `id:>`) and the sequential `PostPaginator`."
)]
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::api::filters::PostFilters;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let client = GelbooruClient::default();
//!
//! let filters = PostFilters::new()
//!     .with_tags(&["1girl", "smile"])
//!     .with_limit(5);
//!
//! let response = client.api().posts().get_list(filters).await?;
//! println!("Posts received: {}", response.data.len());
//! # Ok(())
//! # }
//! ```

use moonclient::response::Json;

use crate::api::filters::PostFilters;
use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::models::common::GelbooruResponse;
use crate::models::post::Post;

/// Endpoint router for Gelbooru posts (`/index.php?page=dapi&s=post&q=index`).
///
/// Encapsulates filtered post list search ([`PostsRoutes::get_list`]),
/// single-post lookup by ID ([`PostsRoutes::get_by_id`]), and the cursor paginator
#[cfg_attr(
    feature = "experimental",
    doc = "([`PostsRoutes::paginate`], when the `experimental` feature is enabled)."
)]
#[cfg_attr(
    not(feature = "experimental"),
    doc = "(`PostsRoutes::paginate`, when the `experimental` feature is enabled)."
)]
///
/// # Example
///
/// ```rust,no_run
/// use gelbooru_api_rs::GelbooruClient;
///
/// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
/// let post = client.api().posts().get_by_id(12582330).await?;
/// println!("Post #{}: {}x{}", post.id, post.width, post.height);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct PostsRoutes {
    /// Gelbooru client adapter with configured network transport.
    client: GelbooruClient,
}

impl PostsRoutes {
    /// Creates a new posts router instance.
    ///
    /// # Arguments
    ///
    /// * `client` — Configured [`GelbooruClient`] instance.
    pub fn new(client: GelbooruClient) -> Self {
        Self { client }
    }

    /// Performs a single raw network request to the posts list endpoint without cursor recalculation.
    async fn fetch_page_raw(&self, query: &PostFilters) -> Result<GelbooruResponse<Post>> {
        let url = crate::build_url!(self.client, "index.php")?;

        let request = self
            .client
            .http
            .get(url)
            .query(&[("page", "dapi"), ("s", "post"), ("q", "index")])
            .query(query);

        let Json(posts): Json<GelbooruResponse<Post>> = self.client.execute(request).await?;
        Ok(posts)
    }

    /// Fetches a list of posts with filtering, pagination, and search support.
    ///
    #[cfg_attr(
        feature = "experimental",
        doc = "When the `experimental` feature is enabled and offset bypass is active ([`GelbooruClient::is_offset_bypass_enabled`], enabled by default), if the requested page exceeds [`GelbooruClient::offset_limit`] (`pid * limit > offset_limit`, default `1_000`), this method automatically resets the offset using an ID cursor (`id:<` or `id:>`) and advances to the target page without hitting `\"Too deep\"`."
    )]
    #[cfg_attr(
        not(feature = "experimental"),
        doc = "When the `experimental` feature is enabled and offset bypass is active (`GelbooruClient::is_offset_bypass_enabled`, enabled by default), if the requested page exceeds `GelbooruClient::offset_limit` (`pid * limit > offset_limit`, default `1_000`), this method automatically resets the offset using an ID cursor (`id:<` or `id:>`) and advances to the target page without hitting `\"Too deep\"`."
    )]
    ///
    /// ### API Specification
    ///
    /// * **HTTP Method:** `GET`
    /// * **Endpoint:** `/index.php?page=dapi&s=post&q=index`
    ///
    /// # Arguments
    ///
    /// * `filters` — Filtering and pagination parameters ([`PostFilters`], or [`None`] / [`()`][primitive@unit] for defaults).
    ///
    /// # Returns
    ///
    /// A [`GelbooruResponse<Post>`] container with pagination metadata and the vector of [`Post`] items.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`] if:
    /// * The server returns the offset wall error (`Too deep`, [`GelbooruError::is_offset_wall`]) when bypass is disabled or sorting is incompatible with ID cursors;
    /// * A network failure occurs ([`GelbooruError::Network`]);
    /// * The server returns an error HTTP status ([`GelbooruError::ApiError`]).
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use gelbooru_api_rs::GelbooruClient;
    /// use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};
    ///
    /// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
    /// let filters = PostFilters::new()
    ///     .with_tags(&["1girl"])
    ///     .with_filter(SearchTag::score(Comparison::Greater, 20))
    ///     .with_limit(5);
    ///
    /// let response = client.api().posts().get_list(filters).await?;
    /// for post in response.data {
    ///     println!("ID: {} | Score: {}", post.id, post.score);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get_list<F>(&self, filters: F) -> Result<GelbooruResponse<Post>>
    where
        F: Into<Option<PostFilters>>,
    {
        let query = filters.into().unwrap_or_default();

        #[cfg(feature = "experimental")]
        if self.client.is_offset_bypass_enabled() && query.id.is_none() {
            let effective_limit = query.limit.unwrap_or(100).clamp(1, 100);
            let offset_limit = self.client.offset_limit();
            let max_safe_pid = offset_limit / effective_limit;
            let pages_per_window = max_safe_pid + 1;
            let remaining_pid = query.pid.unwrap_or(0);

            if remaining_pid >= pages_per_window {
                return self
                    .fetch_with_cursor_jump(query, effective_limit, max_safe_pid, remaining_pid)
                    .await;
            }

            match self.fetch_page_raw(&query).await {
                Ok(resp) => return Ok(resp),
                Err(err)
                    if err.is_offset_wall()
                        && remaining_pid > 0
                        && query.id_cursor_direction().is_some() =>
                {
                    let adaptive_safe_pid = remaining_pid / 2;
                    log::warn!(
                        "{}",
                        crate::tr!(
                            "gelbooru-offset-bypass-reactive-fallback",
                            "pid" => remaining_pid,
                            "max_safe_pid" => adaptive_safe_pid
                        )
                    );
                    return self
                        .fetch_with_cursor_jump(
                            query,
                            effective_limit,
                            adaptive_safe_pid,
                            remaining_pid,
                        )
                        .await;
                }
                Err(err) => return Err(err),
            }
        }

        self.fetch_page_raw(&query).await
    }

    /// Performs a series of windowed ID-cursor jumps (`id:<` / `id:>`) with adaptive window shrinking on `"Too deep"`.
    #[cfg(feature = "experimental")]
    async fn fetch_with_cursor_jump(
        &self,
        query: PostFilters,
        effective_limit: u32,
        mut max_safe_pid: u32,
        mut remaining_pid: u32,
    ) -> Result<GelbooruResponse<Post>> {
        let Some(direction) = query.id_cursor_direction() else {
            log::warn!("{}", crate::tr!("gelbooru-offset-bypass-incompatible-sort"));
            return self.fetch_page_raw(&query).await;
        };

        let mut pages_per_window = max_safe_pid + 1;
        let mut working_query = query;
        working_query.limit = Some(effective_limit);
        let mut last_pivot: Option<u64> = None;

        while remaining_pid >= pages_per_window {
            let mut boundary_query = working_query.clone();
            boundary_query.pid = Some(max_safe_pid);

            let boundary_resp = match self.fetch_page_raw(&boundary_query).await {
                Ok(resp) => resp,
                Err(err) if err.is_offset_wall() => {
                    if max_safe_pid > 0 {
                        max_safe_pid /= 2;
                        pages_per_window = max_safe_pid + 1;
                        log::warn!(
                            "{}",
                            crate::tr!(
                                "gelbooru-offset-bypass-shrink-window",
                                "max_safe_pid" => max_safe_pid
                            )
                        );
                        continue;
                    }
                    return Err(err);
                }
                Err(err) => return Err(err),
            };

            if boundary_resp.data.is_empty() || (boundary_resp.data.len() as u32) < effective_limit {
                // No more posts exist beyond this window — return an empty page
                return Ok(GelbooruResponse {
                    attributes: boundary_resp.attributes,
                    data: Vec::new(),
                });
            }

            let pivot_id = boundary_resp
                .data
                .last()
                .expect(&crate::tr!("gelbooru-expect-boundary-non-empty"))
                .id;

            if last_pivot == Some(pivot_id) {
                return Err(GelbooruError::ApiError {
                    status: 400,
                    message: "GELBOORU_OFFSET_WALL_REACHED".to_string(),
                });
            }
            last_pivot = Some(pivot_id);

            log::debug!(
                "{}",
                crate::tr!(
                    "gelbooru-offset-bypass-cursor-reset",
                    "direction" => direction,
                    "pivot" => pivot_id,
                    "remaining" => remaining_pid - pages_per_window
                )
            );

            working_query = working_query.with_id_cursor(direction, pivot_id);
            remaining_pid -= pages_per_window;
        }

        working_query.pid = Some(remaining_pid);
        self.fetch_page_raw(&working_query).await
    }

    /// Fetches a single post by its numeric identifier `id`.
    ///
    /// ### API Specification
    ///
    /// * **HTTP Method:** `GET`
    /// * **Endpoint:** `/index.php?page=dapi&s=post&q=index&id={id}&limit=1`
    ///
    /// # Arguments
    ///
    /// * `id` — Unique numeric post identifier ([u64]).
    ///
    /// # Returns
    ///
    /// The matching [`Post`] model.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError::NotFound`] if a post with the given `id` does not exist or was deleted.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use gelbooru_api_rs::GelbooruClient;
    ///
    /// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
    /// let post = client.api().posts().get_by_id(12582330).await?;
    /// assert_eq!(post.id, 12582330);
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get_by_id(&self, id: u64) -> Result<Post> {
        let filters = PostFilters::new().with_id(id).with_limit(1);
        let response = self.get_list(filters).await?;

        response
            .data
            .into_iter()
            .next()
            .ok_or(GelbooruError::NotFound)
    }

    /// Creates a sequential [`PostPaginator`] with automatic ID-cursor offset reset.
    ///
    /// Seamlessly iterates through tens of thousands of posts without hitting the `"Too deep"`
    /// pagination wall by automatically resetting `pid` to `0` and updating `id:<` / `id:>` as the limit approaches.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `filters` — Base query filters ([`PostFilters`]).
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use gelbooru_api_rs::GelbooruClient;
    /// use gelbooru_api_rs::api::filters::PostFilters;
    ///
    /// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
    /// let mut paginator = client.api().posts().paginate(
    ///     PostFilters::new().with_tags(&["1girl"]).with_limit(50)
    /// );
    ///
    /// while let Some(page) = paginator.next_page().await? {
    ///     println!("Loaded page with {} posts", page.data.len());
    ///     break;
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[cfg(feature = "experimental")]
    pub fn paginate(&self, filters: PostFilters) -> PostPaginator {
        let start_pid = filters.pid.unwrap_or(0);
        PostPaginator {
            client: self.client.clone(),
            base_filters: filters,
            current_pid: start_pid,
            finished: false,
            last_pivot_id: None,
        }
    }
}

/// Sequential post paginator with automatic ID-cursor offset reset (`id:<` / `id:>`).
///
/// When reaching [`GelbooruClient::offset_limit`] (or encountering [`GelbooruError::is_offset_wall`]),
/// automatically anchors the filter on the last received post's `id` and resets `pid` to `0`,
/// enabling continuous traversal through arbitrarily deep result sets.
///
/// 🧪 **Available only when the `experimental` feature is enabled!**
#[cfg(feature = "experimental")]
#[derive(Clone)]
pub struct PostPaginator {
    client: GelbooruClient,
    base_filters: PostFilters,
    current_pid: u32,
    finished: bool,
    last_pivot_id: Option<u64>,
}

#[cfg(feature = "experimental")]
impl PostPaginator {
    /// Loads the next page of posts or returns [`Ok(None)`][None] when results are exhausted.
    ///
    /// # Returns
    ///
    /// [`Ok(Some(GelbooruResponse<Post>))`][GelbooruResponse] for each non-empty page,
    /// or [`Ok(None)`][None] once all available results have been fetched.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`] on network failures, deserialization errors, or when
    /// an ID cursor cannot be applied to the active sort order.
    pub async fn next_page(&mut self) -> Result<Option<GelbooruResponse<Post>>> {
        if self.finished {
            return Ok(None);
        }

        let effective_limit = self.base_filters.limit.unwrap_or(100).clamp(1, 100);
        let offset_limit = self.client.offset_limit();
        let max_safe_pid = offset_limit / effective_limit;
        let pages_per_window = max_safe_pid + 1;

        if self.current_pid >= pages_per_window
            && let (Some(pivot), Some(direction)) =
                (self.last_pivot_id, self.base_filters.id_cursor_direction())
        {
            log::debug!(
                "{}",
                crate::tr!(
                    "gelbooru-paginator-window-reset",
                    "pages" => pages_per_window,
                    "direction" => direction,
                    "pivot" => pivot
                )
            );
            self.base_filters = self.base_filters.clone().with_id_cursor(direction, pivot);
            self.current_pid = 0;
        }

        let mut page_query = self.base_filters.clone();
        page_query.limit = Some(effective_limit);
        page_query.pid = Some(self.current_pid);

        let routes = PostsRoutes::new(self.client.clone());
        let resp = match routes.fetch_page_raw(&page_query).await {
            Ok(r) => r,
            Err(err) if err.is_offset_wall() => {
                if let (Some(pivot), Some(direction)) =
                    (self.last_pivot_id, self.base_filters.id_cursor_direction())
                {
                    log::debug!(
                        "{}",
                        crate::tr!(
                            "gelbooru-paginator-reactive-reset",
                            "direction" => direction,
                            "pivot" => pivot
                        )
                    );
                    self.base_filters = self.base_filters.clone().with_id_cursor(direction, pivot);
                    self.current_pid = 0;

                    let mut retry_query = self.base_filters.clone();
                    retry_query.limit = Some(effective_limit);
                    retry_query.pid = Some(0);
                    routes.fetch_page_raw(&retry_query).await?
                } else {
                    return Err(err);
                }
            }
            Err(err) => return Err(err),
        };

        if resp.data.is_empty() {
            self.finished = true;
            return Ok(None);
        }

        self.last_pivot_id = resp.data.last().map(|p| p.id);
        if (resp.data.len() as u32) < effective_limit {
            self.finished = true;
        } else {
            self.current_pid += 1;
        }

        Ok(Some(resp))
    }

    /// Returns `true` if the paginator has reached the end of the result set.
    pub fn is_finished(&self) -> bool {
        self.finished
    }
}

#[cfg(test)]
mod tests {
    use crate::api::enums::{Rating, SortField, SortOrder};
    use crate::api::filters::{Comparison, PostFilters, SearchTag};
    use crate::test_common;
    use moonclient::response::Json;

    /// Live JSON Fidelity Round-Trip test for filtered post list retrieval.
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=post&q=index`
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_posts_list_ok() {
        let client = test_common::setup_client(true).await;

        let filters = PostFilters::new()
            .with_tags(&["1girl"])
            .with_filter(SearchTag::id(Comparison::LessOrEqual, 12_582_330))
            .with_limit(3);

        // 1. Fetch typed response through the router
        let response = client
            .api()
            .posts()
            .get_list(filters.clone())
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-post-list"));

        assert!(
            !response.data.is_empty(),
            "Post list must not be empty"
        );

        // 2. Fetch raw JSON through the same client for mirror comparison
        let url = crate::build_url!(client, "index.php").expect(&crate::tr!("gelbooru-expect-build-url"));
        let request = client
            .http
            .get(url)
            .query(&[("page", "dapi"), ("s", "post"), ("q", "index")])
            .query(&filters);

        let Json(raw_json): Json<serde_json::Value> = client
            .execute(request)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-raw-post-list"));

        // 3. Re-serialize and compare field by field
        let reserialized =
            serde_json::to_value(&response).expect(&crate::tr!("gelbooru-expect-serialize-post-response"));

        test_common::assert_json_fidelity(
            raw_json,
            reserialized,
            "JSON Fidelity Round-Trip mismatch when fetching post list!",
        );
    }

    /// Live JSON Fidelity Round-Trip test for fetching a specific post by ID.
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=post&q=index&id=12582330&limit=1`
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_posts_get_by_id_ok() {
        let client = test_common::setup_client(true).await;
        let target_id = 12_582_330_u64;

        // 1. Fetch post through the router
        let post = client
            .api()
            .posts()
            .get_by_id(target_id)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-post-by-id"));

        assert_eq!(post.id, target_id);

        // 2. Fetch raw JSON response
        let url = crate::build_url!(client, "index.php").expect(&crate::tr!("gelbooru-expect-build-url"));
        let filters = PostFilters::new().with_id(target_id).with_limit(1);
        let request = client
            .http
            .get(url)
            .query(&[("page", "dapi"), ("s", "post"), ("q", "index")])
            .query(&filters);

        let Json(raw_json): Json<serde_json::Value> = client
            .execute(request)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-raw-post"));

        let raw_post = raw_json["post"][0].clone();
        let reserialized = serde_json::to_value(&post).expect(&crate::tr!("gelbooru-expect-serialize-post"));

        test_common::assert_json_fidelity(
            raw_post,
            reserialized,
            "JSON Fidelity Round-Trip mismatch for post by ID!",
        );
    }

    /// Live test for advanced post search filters (`md5`, `rating`, `sort:id:desc`).
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=post&q=index`
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_posts_filters_ok() {
        let client = test_common::setup_client(true).await;

        // 1. MD5 filter + Fidelity check
        let md5_hash = "d87cb40c9d9aa4a592970ffaf026e521";
        let md5_filters = PostFilters::new()
            .with_filter(SearchTag::md5(md5_hash))
            .with_limit(1);

        let md5_resp = client
            .api()
            .posts()
            .get_list(md5_filters.clone())
            .await
            .expect(&crate::tr!("gelbooru-expect-request-md5-filter"));
        assert_eq!(md5_resp.data.len(), 1);
        assert_eq!(md5_resp.data[0].hash, md5_hash);

        let url = crate::build_url!(client, "index.php").expect(&crate::tr!("gelbooru-expect-build-url"));
        let raw_req = client
            .http
            .get(url)
            .query(&[("page", "dapi"), ("s", "post"), ("q", "index")])
            .query(&md5_filters);
        let Json(raw_json): Json<serde_json::Value> = client
            .execute(raw_req)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-raw-md5"));

        let reserialized =
            serde_json::to_value(&md5_resp).expect(&crate::tr!("gelbooru-expect-serialize-md5-response"));
        test_common::assert_json_fidelity(
            raw_json,
            reserialized,
            "JSON Fidelity mismatch for md5 filter!",
        );

        // 2. Rating filter + descending ID sort
        let sorted_filters = PostFilters::new()
            .with_filter(SearchTag::rating(Rating::General))
            .with_filter(SearchTag::id(Comparison::LessOrEqual, 12_582_330))
            .with_filter(SearchTag::sort(SortField::Id, SortOrder::Desc))
            .with_limit(3);

        let sorted_resp = client
            .api()
            .posts()
            .get_list(sorted_filters)
            .await
            .expect(&crate::tr!("gelbooru-expect-request-rating-sort"));
        assert_eq!(sorted_resp.data.len(), 3);
        assert!(
            sorted_resp
                .data
                .iter()
                .all(|p| p.rating == Rating::General && p.id <= 12_582_330)
        );
        assert!(sorted_resp.data.windows(2).all(|w| w[0].id > w[1].id));
    }

    /// Live test for experimental Gelbooru offset wall bypass (`Too deep` when `offset > 1_000`) via ID cursor.
    ///
    /// Verifies:
    /// 1. With bypass disabled (`set_offset_bypass(false)`), `limit=100, pid=25` (`offset=2_500 > 1_000`) fails with [`GelbooruError::is_offset_wall`];
    /// 2. With bypass enabled (`set_offset_bypass(true)`), the same query transparently resets the offset via `id:<` and returns valid posts.
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=post&q=index`
    #[cfg(feature = "experimental")]
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_posts_offset_bypass_ok() {
        let client = test_common::setup_client(true).await;

        let deep_filters = PostFilters::new()
            .with_filter(SearchTag::id(Comparison::LessOrEqual, 12_582_330))
            .with_limit(100)
            .with_page(25);

        // 1. Disable bypass and verify the server actually hits the offset wall
        client.set_offset_bypass(false);
        let wall_err = client
            .api()
            .posts()
            .get_list(deep_filters.clone())
            .await
            .expect_err(&crate::tr!("gelbooru-expect-offset-wall-error"));
        assert!(
            wall_err.is_offset_wall(),
            "Expected is_offset_wall() == true, got: {:?}",
            wall_err
        );

        // 2. Re-enable bypass and verify transparent traversal past offset 1,000+ (page 25 = 2,500 posts)
        client.set_offset_bypass(true);
        let bypassed = client
            .api()
            .posts()
            .get_list(deep_filters)
            .await
            .expect(&crate::tr!("gelbooru-expect-offset-bypass-success"));

        assert!(
            !bypassed.data.is_empty(),
            "Post list after offset wall bypass must not be empty"
        );
        assert!(
            bypassed.data.iter().all(|p| p.id < 12_582_330),
            "All posts past the 1,000 window must have IDs strictly less than the pivot"
        );
        assert!(bypassed.data.windows(2).all(|w| w[0].id > w[1].id));
    }

    /// Live test for the sequential cursor paginator [`PostPaginator`][super::PostPaginator].
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=post&q=index`
    #[cfg(feature = "experimental")]
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_posts_paginator_ok() {
        let client = test_common::setup_client(true).await;

        // Use an artificially low offset threshold of 0 (pages_per_window = 1) to test reset on page 2
        client.set_offset_limit(0);

        let mut paginator = client.api().posts().paginate(
            PostFilters::new()
                .with_filter(SearchTag::id(Comparison::LessOrEqual, 12_582_330))
                .with_limit(5),
        );

        let page1 = paginator
            .next_page()
            .await
            .expect(&crate::tr!("gelbooru-expect-load-page", "page" => 1))
            .expect(&crate::tr!("gelbooru-expect-page-non-empty", "page" => 1));
        assert_eq!(page1.data.len(), 5);

        let page2 = paginator
            .next_page()
            .await
            .expect(&crate::tr!("gelbooru-expect-load-page", "page" => 2))
            .expect(&crate::tr!("gelbooru-expect-page-non-empty", "page" => 2));
        assert_eq!(page2.data.len(), 5);

        let last_p1 = page1.data.last().unwrap().id;
        let first_p2 = page2.data.first().unwrap().id;
        assert!(
            first_p2 < last_p1,
            "First ID of page 2 ({}) must be less than last ID of page 1 ({})",
            first_p2,
            last_p1
        );
    }
}
