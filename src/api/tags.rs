//! Module for interacting with tag metadata and autocomplete in the Gelbooru API ([`TagsRoutes`]).
//!
//! Provides methods to search tags by name, wildcard pattern, and numeric ranges
//! (`index.php?page=dapi&s=tag&q=index`), as well as fast search query autocomplete
//! (`index.php?page=autocomplete2`).
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::api::filters::TagFilters;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let client = GelbooruClient::default();
//!
//! let tags = client.api().tags().get_list(TagFilters::new().with_name("1girl")).await?;
//! println!("Tags found: {}", tags.data.len());
//! # Ok(())
//! # }
//! ```

use moonclient::response::Json;

use crate::api::filters::TagFilters;
use crate::client::GelbooruClient;
use crate::error::Result;
use crate::models::common::GelbooruResponse;
use crate::models::tag::{AutocompleteResult, Tag};

/// Endpoint router for Gelbooru tag metadata and autocomplete.
///
/// Provides methods for searching the tag dictionary ([`TagsRoutes::get_list`])
/// and fast prefix autocomplete ([`TagsRoutes::autocomplete`]).
///
/// # Example
///
/// ```rust,no_run
/// use gelbooru_api_rs::GelbooruClient;
///
/// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
/// let suggestions = client.api().tags().autocomplete("1girl", 5).await?;
/// for item in suggestions {
///     println!("{} ({})", item.value, item.post_count);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct TagsRoutes {
    /// Gelbooru client adapter with configured network transport.
    client: GelbooruClient,
}

impl TagsRoutes {
    /// Creates a new tag router instance.
    ///
    /// # Arguments
    ///
    /// * `client` — Configured [`GelbooruClient`] instance.
    pub fn new(client: GelbooruClient) -> Self {
        Self { client }
    }

    /// Searches tag metadata matching the specified criteria.
    ///
    /// ### API Specification
    ///
    /// * **HTTP Method:** `GET`
    /// * **Endpoint:** `/index.php?page=dapi&s=tag&q=index`
    ///
    /// # Arguments
    ///
    /// * `filters` — Filtering and sorting parameters ([`TagFilters`], or [`None`] / [`()`][primitive@unit]).
    ///
    /// # Returns
    ///
    /// A [`GelbooruResponse<Tag>`] container with pagination metadata and the list of [`Tag`] items.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`][crate::GelbooruError] on network failures, HTTP errors, or invalid response formats.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use gelbooru_api_rs::GelbooruClient;
    /// use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
    /// use gelbooru_api_rs::api::filters::TagFilters;
    ///
    /// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
    /// let filters = TagFilters::new()
    ///     .with_name_pattern("rust%")
    ///     .with_sorting(TagSortField::Count)
    ///     .with_order(SortOrder::Desc)
    ///     .with_limit(5);
    ///
    /// let tags = client.api().tags().get_list(filters).await?;
    /// for tag in tags.data {
    ///     println!("{} (posts: {})", tag.name, tag.count);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn get_list<F>(&self, filters: F) -> Result<GelbooruResponse<Tag>>
    where
        F: Into<Option<TagFilters>>,
    {
        let url = crate::build_url!(self.client, "index.php")?;

        let query = filters.into().unwrap_or_default();

        let request = self
            .client
            .http
            .get(url)
            .query(&[("page", "dapi"), ("s", "tag"), ("q", "index")])
            .query(&query);

        let Json(tags): Json<GelbooruResponse<Tag>> = self.client.execute(request).await?;
        Ok(tags)
    }

    /// Performs fast tag autocomplete for a query prefix.
    ///
    /// Uses the dedicated `autocomplete2` endpoint, which returns a flat array of
    /// [`AutocompleteResult`] items without a [`GelbooruResponse`] wrapper.
    ///
    /// ### API Specification
    ///
    /// * **HTTP Method:** `GET`
    /// * **Endpoint:** `/index.php?page=autocomplete2&term={term}&limit={limit}&type=tag_query`
    ///
    /// # Arguments
    ///
    /// * `term` — Tag name prefix to search suggestions for (`&`[`str`]).
    /// * `limit` — Maximum number of suggestions to return ([u32]).
    ///
    /// # Returns
    ///
    /// A vector of autocomplete suggestions ([`Vec<AutocompleteResult>`][Vec]).
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`][crate::GelbooruError] on network errors or response deserialization failures.
    ///
    /// # Example
    ///
    /// ```rust,no_run
    /// use gelbooru_api_rs::GelbooruClient;
    ///
    /// # async fn example(client: &GelbooruClient) -> Result<(), Box<dyn std::error::Error>> {
    /// let suggestions = client.api().tags().autocomplete("1girl", 5).await?;
    /// assert!(!suggestions.is_empty());
    /// # Ok(())
    /// # }
    /// ```
    pub async fn autocomplete(&self, term: &str, limit: u32) -> Result<Vec<AutocompleteResult>> {
        let url = crate::build_url!(self.client, "index.php")?;

        let request = self.client.http.get(url).query(&[
            ("page", "autocomplete2"),
            ("term", term),
            ("limit", &limit.to_string()),
            ("type", "tag_query"),
        ]);

        let Json(autocomplete): Json<Vec<AutocompleteResult>> =
            self.client.execute(request).await?;
        Ok(autocomplete)
    }
}

#[cfg(test)]
mod tests {
    use crate::api::enums::{SortOrder, TagSortField};
    use crate::api::filters::TagFilters;
    use crate::test_common;
    use moonclient::response::Json;

    /// Live JSON Fidelity Round-Trip test for the tag metadata list endpoint.
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=tag&q=index`
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_tags_list_ok() {
        let client = test_common::setup_client(true).await;

        let filters = TagFilters::new()
            .with_names(&["1girl", "cat_ears"])
            .with_sorting(TagSortField::Count)
            .with_order(SortOrder::Desc);

        // 1. Fetch typed data through the router
        let response = client
            .api()
            .tags()
            .get_list(filters.clone())
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-tag-list"));

        assert!(
            !response.data.is_empty(),
            "Tag list must not be empty"
        );

        // 2. Fetch raw JSON response for mirror comparison
        let url = crate::build_url!(client, "index.php").expect(&crate::tr!("gelbooru-expect-build-url"));
        let request = client
            .http
            .get(url)
            .query(&[("page", "dapi"), ("s", "tag"), ("q", "index")])
            .query(&filters);

        let Json(raw_json): Json<serde_json::Value> = client
            .execute(request)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-raw-tag-list"));

        // 3. Re-serialize and compare field by field
        let reserialized =
            serde_json::to_value(&response).expect(&crate::tr!("gelbooru-expect-serialize-tag-response"));

        test_common::assert_json_fidelity(
            raw_json,
            reserialized,
            "JSON Fidelity Round-Trip mismatch for tag list!",
        );
    }

    /// Live JSON Fidelity Round-Trip test for tag autocomplete.
    ///
    /// **API Endpoint:** `GET /index.php?page=autocomplete2&type=tag_query`
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_tags_autocomplete_ok() {
        let client = test_common::setup_client(true).await;
        let term = "1girl";
        let limit = 5_u32;

        // 1. Fetch suggestions through the router
        let suggestions = client
            .api()
            .tags()
            .autocomplete(term, limit)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-autocomplete"));

        assert!(
            !suggestions.is_empty(),
            "Autocomplete suggestion list must not be empty"
        );

        // 2. Fetch raw JSON response for mirror comparison
        let url = crate::build_url!(client, "index.php").expect(&crate::tr!("gelbooru-expect-build-url"));
        let request = client.http.get(url).query(&[
            ("page", "autocomplete2"),
            ("term", term),
            ("limit", &limit.to_string()),
            ("type", "tag_query"),
        ]);

        let Json(raw_json): Json<serde_json::Value> = client
            .execute(request)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-raw-autocomplete"));

        // 3. Re-serialize and compare field by field
        let reserialized = serde_json::to_value(&suggestions)
            .expect(&crate::tr!("gelbooru-expect-serialize-autocomplete"));

        test_common::assert_json_fidelity(
            raw_json,
            reserialized,
            "JSON Fidelity Round-Trip mismatch for tag autocomplete!",
        );
    }
}
