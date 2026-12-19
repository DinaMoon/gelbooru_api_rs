//! Filtering, pagination, and search meta-tag module for the Gelbooru API ([`PostFilters`][crate::api::filters::PostFilters], [`TagFilters`][crate::api::filters::TagFilters], [`SearchTag`][crate::api::filters::SearchTag], [`Comparison`][crate::api::filters::Comparison]).
//!
//! Provides strongly typed fluent query builders for posts and tags:
//! - Basic tag filters, exclusions (`-tag`), and wildcards (`*`);
//! - Numeric comparisons [`Comparison`][crate::api::filters::Comparison] (`>`, `>=`, `<`, `<=`, `=`) for `id`, `score`, `width`, `height`;
//! - Filters by [`Rating`][crate::api::enums::Rating], MD5 hash, owner (`user:`), source (`source:`), and sorting ([`SortField`][crate::api::enums::SortField], [`SortOrder`][crate::api::enums::SortOrder], `sort:random`);
#![cfg_attr(
    feature = "experimental",
    doc = "- When `experimental` is enabled: ID-cursor management methods ([`PostFilters::with_id_cursor`][crate::api::filters::PostFilters::with_id_cursor], [`PostFilters::with_id_less_than`][crate::api::filters::PostFilters::with_id_less_than], [`PostFilters::next_cursor_from_posts`][crate::api::filters::PostFilters::next_cursor_from_posts], etc.)"
)]
#![cfg_attr(
    not(feature = "experimental"),
    doc = "- When `experimental` is enabled: ID-cursor management methods (`with_id_cursor`, `with_id_less_than`, `next_cursor_from_posts`, etc.)"
)]
//!   for transparent offset reset and pagination wall (`Too deep`) bypass.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::api::enums::{Rating, SortField, SortOrder};
//! use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};
//!
//! let filters = PostFilters::new()
//!     .with_tags(&["1girl", "smile"])
//!     .with_filter(SearchTag::rating(Rating::General))
//!     .with_filter(SearchTag::width(Comparison::GreaterOrEqual, 1920))
//!     .with_filter(SearchTag::sort(SortField::Score, SortOrder::Desc))
//!     .with_limit(10);
//!
//! assert_eq!(
//!     filters.tags_query.as_deref(),
//!     Some("1girl smile rating:general width:>=1920 sort:score:desc")
//! );
//! ```

use serde::Serialize;

use crate::api::enums::{Rating, SortField, SortOrder, TagSortField};

/// Filtering and pagination parameters for searching posts ([`PostsRoutes::get_list`][crate::api::posts::PostsRoutes::get_list]).
///
/// Built in a fluent style with automatic generation of the `tags` search query string.
///
/// # Example
///
/// ```rust
/// use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};
///
/// let filters = PostFilters::new()
///     .with_tags(&["landscape"])
///     .with_filter(SearchTag::score(Comparison::Greater, 20))
///     .with_limit(5)
///     .with_page(0);
///
/// assert_eq!(filters.limit, Some(5));
/// assert_eq!(filters.pid, Some(0));
/// ```
#[derive(Debug, Default, Serialize, Clone, PartialEq, Eq)]
pub struct PostFilters {
    /// Maximum number of posts per page (maximum `100`, [Option]\<[u32]\>).
    pub limit: Option<u32>,
    /// Pagination page number (`pid`, starting at `0`; [Option]\<[u32]\>).
    pub pid: Option<u32>,
    /// Specific numeric post ID for single-post lookup ([Option]\<[u64]\>).
    pub id: Option<u64>,
    /// Resulting tags and meta-filters string sent as the `tags` query parameter ([Option]\<[String]\>).
    #[serde(rename = "tags")]
    pub tags_query: Option<String>,

    /// Internal collection of typed search tags and meta-filters ([Vec]\<[`SearchTag`]\>).
    #[serde(skip)]
    pub advanced_tags: Vec<SearchTag>,
}

impl PostFilters {
    /// Creates an empty post filter set with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the maximum number of posts per page (typically up to `100`).
    ///
    /// # Arguments
    ///
    /// * `limit` — Number of posts per page ([u32]).
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Sets the requested pagination page index (`pid`, zero-based).
    ///
    /// # Arguments
    ///
    /// * `page` — Page index ([u32]).
    pub fn with_page(mut self, page: u32) -> Self {
        self.pid = Some(page);
        self
    }

    /// Appends plain text tags to the search query.
    ///
    /// # Arguments
    ///
    /// * `tags` — Slice of tag name strings (`&[&`[`str`]`]`).
    pub fn with_tags(mut self, tags: &[&str]) -> Self {
        for t in tags {
            // Use the static constructor
            self.advanced_tags.push(SearchTag::general(t.to_string()));
        }
        self.update_query();
        self
    }

    /// Appends a single typed [`SearchTag`] filter.
    ///
    /// # Arguments
    ///
    /// * `filter` — A [`SearchTag`] instance.
    pub fn with_filter(mut self, filter: SearchTag) -> Self {
        self.advanced_tags.push(filter);
        self.update_query();
        self
    }

    /// Appends a collection of typed [`SearchTag`] filters in one call.
    ///
    /// # Arguments
    ///
    /// * `filters` — Vector of filters ([Vec]\<[`SearchTag`]\>).
    pub fn with_filters(mut self, filters: Vec<SearchTag>) -> Self {
        self.advanced_tags.extend(filters);
        self.update_query();
        self
    }

    /// Internal helper that rebuilds the `tags_query` string from [`Self::advanced_tags`].
    fn update_query(&mut self) {
        if self.advanced_tags.is_empty() {
            self.tags_query = None;
        } else {
            // Invokes Display for SearchTag, handling '-', '*', and warning logs.
            let query = self
                .advanced_tags
                .iter()
                .map(|t| t.to_string())
                .collect::<Vec<_>>()
                .join(" ");
            self.tags_query = Some(query);
        }
    }

    /// Sets an exact filter for a single post identifier (`id` query parameter).
    ///
    /// # Arguments
    ///
    /// * `id` — Post identifier ([u64]).
    pub fn with_id(mut self, id: u64) -> Self {
        self.id = Some(id);
        self
    }

    // -------------------------------------------------------------------------
    // EXPERIMENTAL ID-CURSOR NAVIGATION AND OFFSET RESET
    // -------------------------------------------------------------------------

    /// Sets or updates an ID cursor bound (`id:<`, `id:<=`, `id:>`, `id:>=`, `id:`)
    /// and resets `pid` to `0` to bypass the Gelbooru offset wall (`Too deep`).
    ///
    /// Replaces any previous cursor in the same direction (e.g., `id:<` replaces an older `id:<` or `id:<=`),
    /// while **preserving** the opposite range bound (e.g., `id:>=1000` is kept when updating `id:<50000`).
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `comparison` — Comparison operator ([`Comparison`]).
    /// * `pivot_id` — Anchor post ID ([u64]).
    ///
    /// # Example
    ///
    /// ```rust
    /// use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};
    ///
    /// let filters = PostFilters::new()
    ///     .with_tags(&["1girl"])
    ///     .with_filter(SearchTag::id(Comparison::GreaterOrEqual, 1_000_000))
    ///     .with_page(250)
    ///     .with_id_cursor(Comparison::Less, 12_582_330);
    ///
    /// assert_eq!(filters.pid, Some(0));
    /// assert_eq!(
    ///     filters.tags_query.as_deref(),
    ///     Some("1girl id:>=1000000 id:<12582330")
    /// );
    /// ```
    #[cfg(feature = "experimental")]
    pub fn with_id_cursor(mut self, comparison: Comparison, pivot_id: u64) -> Self {
        // If tags_query was set manually without advanced_tags, migrate tokens carefully
        if self.advanced_tags.is_empty()
            && let Some(raw) = self.tags_query.take()
        {
            for token in raw.split_whitespace() {
                if !is_raw_id_token_same_direction(token, comparison) {
                    self.advanced_tags.push(SearchTag::general(token));
                }
            }
        }

        // Remove older non-negated cursors in the same direction, keeping opposite bounds
        self.advanced_tags.retain(|tag| {
            if tag.negated {
                return true;
            }
            match tag.kind {
                TagKind::Id(existing, _) => !comparison.same_direction(existing),
                _ => true,
            }
        });

        self.advanced_tags.push(SearchTag::id(comparison, pivot_id));
        self.pid = Some(0);
        self.update_query();
        self
    }

    /// Resets the offset (`pid = 0`) and sets an anchor ID filter with the given [`Comparison`].
    ///
    /// Semantic alias for [`PostFilters::with_id_cursor`].
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `comparison` — Comparison operator ([`Comparison`]).
    /// * `pivot_id` — Anchor post ID ([u64]).
    #[cfg(feature = "experimental")]
    pub fn reset_offset_with_id(self, comparison: Comparison, pivot_id: u64) -> Self {
        self.with_id_cursor(comparison, pivot_id)
    }

    /// Resets the offset (`pid = 0`) and adds an `id:<{id}` cursor for downward pagination (`id:desc`).
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `id` — Exclusive upper post ID bound ([u64]).
    #[cfg(feature = "experimental")]
    pub fn with_id_less_than(self, id: u64) -> Self {
        self.with_id_cursor(Comparison::Less, id)
    }

    /// Resets the offset (`pid = 0`) and adds an `id:<={id}` cursor.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `id` — Inclusive upper post ID bound ([u64]).
    #[cfg(feature = "experimental")]
    pub fn with_id_less_or_equal(self, id: u64) -> Self {
        self.with_id_cursor(Comparison::LessOrEqual, id)
    }

    /// Resets the offset (`pid = 0`) and adds an `id:>{id}` cursor for upward pagination (`id:asc`).
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `id` — Exclusive lower post ID bound ([u64]).
    #[cfg(feature = "experimental")]
    pub fn with_id_greater_than(self, id: u64) -> Self {
        self.with_id_cursor(Comparison::Greater, id)
    }

    /// Resets the offset (`pid = 0`) and adds an `id:>={id}` cursor.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `id` — Inclusive lower post ID bound ([u64]).
    #[cfg(feature = "experimental")]
    pub fn with_id_greater_or_equal(self, id: u64) -> Self {
        self.with_id_cursor(Comparison::GreaterOrEqual, id)
    }

    /// Determines the ID cursor step direction based on the active sort order.
    ///
    /// - If no sort is specified or `sort:id:desc` is active, returns [`Some`]`(`[`Comparison::Less`]`)` (`id:<`);
    /// - If `sort:id:asc` is active, returns [`Some`]`(`[`Comparison::Greater`]`)` (`id:>`);
    /// - For non-ID sorts (`score`, `rating`, `random`, etc.), returns [`None`] because a monotonic ID cursor cannot be used.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    #[cfg(feature = "experimental")]
    pub fn id_cursor_direction(&self) -> Option<Comparison> {
        let mut direction = Some(Comparison::Less);
        let mut found_explicit_sort = false;

        for tag in self.advanced_tags.iter().rev() {
            if tag.negated {
                continue;
            }
            match &tag.kind {
                TagKind::Sort {
                    field: SortField::Id,
                    order: SortOrder::Desc,
                } => {
                    direction = Some(Comparison::Less);
                    found_explicit_sort = true;
                    break;
                }
                TagKind::Sort {
                    field: SortField::Id,
                    order: SortOrder::Asc,
                } => {
                    direction = Some(Comparison::Greater);
                    found_explicit_sort = true;
                    break;
                }
                TagKind::Sort { .. } | TagKind::SortRandom { .. } => {
                    direction = None;
                    found_explicit_sort = true;
                    break;
                }
                TagKind::General(raw) if raw.starts_with("sort:") => {
                    direction = parse_raw_sort_direction(raw);
                    found_explicit_sort = true;
                    break;
                }
                _ => {}
            }
        }

        if !found_explicit_sort
            && let Some(ref raw_query) = self.tags_query
        {
            for token in raw_query.split_whitespace().rev() {
                if token.starts_with("sort:") {
                    direction = parse_raw_sort_direction(token);
                    break;
                }
            }
        }

        direction
    }

    /// Builds the next cursor-based [`PostFilters`] from the last post of the previous page.
    ///
    /// Automatically chooses [`Comparison::Less`] (for `id:desc` / default) or [`Comparison::Greater`]
    /// (for `id:asc`) and sets `pid = Some(0)`. Returns [`None`] if the slice is empty or
    /// the current sort order is incompatible with ID cursors.
    ///
    /// 🧪 **Available only when the `experimental` feature is enabled!**
    ///
    /// # Arguments
    ///
    /// * `posts` — Slice of posts from the current page (`&[`[`Post`][crate::models::post::Post]`]`).
    #[cfg(feature = "experimental")]
    pub fn next_cursor_from_posts(&self, posts: &[crate::models::post::Post]) -> Option<Self> {
        let direction = self.id_cursor_direction()?;
        let pivot_id = posts.last()?.id;
        Some(self.clone().with_id_cursor(direction, pivot_id))
    }
}

/// Checks the ID cursor direction from a raw `sort:...` token.
#[cfg(feature = "experimental")]
fn parse_raw_sort_direction(token: &str) -> Option<Comparison> {
    match token {
        "sort:id:desc" => Some(Comparison::Less),
        "sort:id:asc" => Some(Comparison::Greater),
        _ => None,
    }
}

/// Checks whether a raw string token is an ID filter pointing in the same comparison direction.
#[cfg(feature = "experimental")]
fn is_raw_id_token_same_direction(token: &str, comparison: Comparison) -> bool {
    let Some(rest) = token.strip_prefix("id:") else {
        return false;
    };
    match comparison {
        Comparison::Less | Comparison::LessOrEqual => rest.starts_with('<'),
        Comparison::Greater | Comparison::GreaterOrEqual => rest.starts_with('>'),
        Comparison::Equal => !rest.starts_with('<') && !rest.starts_with('>'),
    }
}

/// Filtering parameters for searching tag metadata ([`TagsRoutes::get_list`][crate::api::tags::TagsRoutes::get_list]).
///
/// # Example
///
/// ```rust
/// use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
/// use gelbooru_api_rs::api::filters::TagFilters;
///
/// let filters = TagFilters::new()
///     .with_name_pattern("rust%")
///     .with_sorting(TagSortField::Count)
///     .with_order(SortOrder::Desc)
///     .with_limit(10);
///
/// assert_eq!(filters.name_pattern.as_deref(), Some("rust%"));
/// ```
#[derive(Debug, Default, Serialize, Clone, PartialEq, Eq)]
pub struct TagFilters {
    /// Maximum number of tags returned (defaults to `100`, [Option]\<[u32]\>).
    pub limit: Option<u32>,
    /// Specific numeric tag ID ([Option]\<[u64]\>).
    pub id: Option<u64>,
    /// Fetch tags with ID strictly greater than this value for sequential pagination ([Option]\<[u64]\>).
    pub after_id: Option<u64>,
    /// Search by exact single tag name ([Option]\<[String]\>).
    pub name: Option<String>,
    /// Search by multiple space-separated exact tag names ([Option]\<[String]\>).
    pub names: Option<String>,
    /// Search by SQL LIKE pattern (`_` = single char, `%` = any substring; [Option]\<[String]\>).
    pub name_pattern: Option<String>,
    /// Tag sort direction ([Option]\<[`SortOrder`]\>).
    pub order: Option<SortOrder>,
    /// Tag sort field ([Option]\<[`TagSortField`]\>).
    pub orderby: Option<TagSortField>,
}

impl TagFilters {
    /// Creates an empty tag filter set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the maximum number of tags returned.
    ///
    /// # Arguments
    ///
    /// * `limit` — Maximum tag count ([u32]).
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Filters by a specific numeric tag ID.
    ///
    /// # Arguments
    ///
    /// * `id` — Tag identifier ([u64]).
    pub fn with_id(mut self, id: u64) -> Self {
        self.id = Some(id);
        self
    }

    /// Sets the lower ID bound for tag list pagination (`after_id`).
    ///
    /// # Arguments
    ///
    /// * `after_id` — Identifier of the last fetched tag ([u64]).
    pub fn with_after_id(mut self, after_id: u64) -> Self {
        self.after_id = Some(after_id);
        self
    }

    /// Searches by exact match of a single tag name.
    ///
    /// # Arguments
    ///
    /// * `name` — Exact tag name (`&`[`str`]).
    pub fn with_name(mut self, name: &str) -> Self {
        self.name = Some(name.to_string());
        self
    }

    /// Searches by multiple exact tag names (the API expects a space-separated string).
    ///
    /// # Arguments
    ///
    /// * `names` — Slice of exact tag names (`&[&`[`str`]`]`).
    pub fn with_names(mut self, names: &[&str]) -> Self {
        self.names = Some(names.join(" "));
        self
    }

    /// Searches using a wildcard pattern (`LIKE`: `_` for a single character, `%` for any sequence).
    ///
    /// # Arguments
    ///
    /// * `name_pattern` — Tag name pattern (`&`[`str`]).
    pub fn with_name_pattern(mut self, name_pattern: &str) -> Self {
        self.name_pattern = Some(name_pattern.to_string());
        self
    }

    /// Sets the tag sort order ([`SortOrder::Asc`] or [`SortOrder::Desc`]).
    ///
    /// # Arguments
    ///
    /// * `order` — Sort direction ([`SortOrder`]).
    pub fn with_order(mut self, order: SortOrder) -> Self {
        self.order = Some(order);
        self
    }

    /// Sets the tag sort field ([`TagSortField`]).
    ///
    /// # Arguments
    ///
    /// * `field` — Sort field ([`TagSortField`]).
    pub fn with_sorting(mut self, field: TagSortField) -> Self {
        self.orderby = Some(field);
        self
    }
}

/// Numeric comparison operators for meta-filters (`id`, `score`, `width`, `height`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    /// Strictly greater than (`>`).
    Greater,
    /// Greater than or equal to (`>=`).
    GreaterOrEqual,
    /// Strictly less than (`<`).
    Less,
    /// Less than or equal to (`<=`).
    LessOrEqual,
    /// Exact equality (the prefix is omitted in Gelbooru syntax).
    Equal,
}

impl Comparison {
    /// List of all syntactic numeric comparison operators supported in Gelbooru filters.
    pub const VARIANTS: &'static [&'static str] = &[">", ">=", "<", "<=", "="];

    /// Checks whether two comparison operators specify the same range bound direction.
    #[cfg(feature = "experimental")]
    #[inline]
    fn same_direction(self, other: Self) -> bool {
        matches!(
            (self, other),
            (
                Self::Less | Self::LessOrEqual,
                Self::Less | Self::LessOrEqual
            ) | (
                Self::Greater | Self::GreaterOrEqual,
                Self::Greater | Self::GreaterOrEqual
            ) | (Self::Equal, Self::Equal)
        )
    }
}

impl std::fmt::Display for Comparison {
    /// Formats the comparison operator into its Gelbooru meta-tag prefix (`>`, `>=`, `<`, `<=`, or empty for `=`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Comparison::Greater => write!(f, ">"),
            Comparison::GreaterOrEqual => write!(f, ">="),
            Comparison::Less => write!(f, "<"),
            Comparison::LessOrEqual => write!(f, "<="),
            Comparison::Equal => Ok(()),
        }
    }
}

impl<'de> serde::Deserialize<'de> for Comparison {
    /// Deserializes a Gelbooru numeric comparison operator string (`>`, `>=`, `<`, `<=`, or `=`).
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim() {
            ">" => Ok(Self::Greater),
            ">=" => Ok(Self::GreaterOrEqual),
            "<" => Ok(Self::Less),
            "<=" => Ok(Self::LessOrEqual),
            "=" => Ok(Self::Equal),
            unknown => Err(serde::de::Error::unknown_variant(unknown, Self::VARIANTS)),
        }
    }
}

impl serde::Serialize for Comparison {
    /// Serializes the comparison operator as its canonical symbol string (`>`, `>=`, `<`, `<=`, or `=`).
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let s = match self {
            Self::Greater => ">",
            Self::GreaterOrEqual => ">=",
            Self::Less => "<",
            Self::LessOrEqual => "<=",
            Self::Equal => "=",
        };
        serializer.serialize_str(s)
    }
}

/// Internal representation of search tag and meta-filter variants.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TagKind {
    General(String),
    Exclude(String),
    Id(Comparison, u64),
    Score(Comparison, i32),
    Width(Comparison, u32),
    Height(Comparison, u32),
    Md5(String),
    Rating(Rating),
    Owner(String),
    Source(String),
    Sort { field: SortField, order: SortOrder },
    SortRandom { seed: Option<u32> },
}

/// Type-safe search tag or meta-filter for [`PostFilters`].
///
/// Supports logical negation ([`SearchTag::not`]) and wildcard ([`SearchTag::wildcard`]) modifiers.
///
/// # Example
///
/// ```rust
/// use gelbooru_api_rs::api::enums::Rating;
/// use gelbooru_api_rs::api::filters::{Comparison, SearchTag};
///
/// let tag = SearchTag::owner("danbooru").wildcard();
/// assert_eq!(tag.to_string(), "user:danbooru*");
///
/// let not_explicit = SearchTag::rating(Rating::Explicit).not();
/// assert_eq!(not_explicit.to_string(), "-rating:explicit");
///
/// let high_score = SearchTag::score(Comparison::GreaterOrEqual, 50);
/// assert_eq!(high_score.to_string(), "score:>=50");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchTag {
    kind: TagKind,
    negated: bool,
    is_wildcard: bool,
}

impl SearchTag {
    // --- Internal constructor ---
    fn new(kind: TagKind) -> Self {
        Self {
            kind,
            negated: false,
            is_wildcard: false,
        }
    }

    // --- Modifiers ---

    /// Negates the filter by prepending the `-` exclusion prefix.
    #[allow(clippy::should_implement_trait)]
    pub fn not(mut self) -> Self {
        self.negated = true;
        self
    }

    /// Appends a `*` wildcard to the tag (supported for general tags, `md5`, `user`, and `source`).
    ///
    /// If the meta-tag kind does not support `*`, logs a warning via `log::warn!` and ignores the modifier.
    pub fn wildcard(mut self) -> Self {
        if self.supports_wildcard() {
            self.is_wildcard = true;
        } else {
            log::warn!("{}", crate::tr!("gelbooru-filter-wildcard-unsupported"));
        }
        self
    }

    fn supports_wildcard(&self) -> bool {
        matches!(
            self.kind,
            TagKind::General(_) | TagKind::Md5(_) | TagKind::Owner(_) | TagKind::Source(_)
        )
    }

    // --- Public constructors (static methods) ---

    /// Creates a plain search tag (e.g., `"1girl"`).
    pub fn general(t: impl Into<String>) -> Self {
        Self::new(TagKind::General(t.into()))
    }

    /// Creates an exclusion tag (`-{tag}`).
    pub fn exclude(t: impl Into<String>) -> Self {
        Self::new(TagKind::Exclude(t.into()))
    }

    /// Creates a post ID filter (`id:{op}{v}`, e.g., `id:>=12000000` or `id:<12582330`).
    pub fn id(c: Comparison, v: u64) -> Self {
        Self::new(TagKind::Id(c, v))
    }

    /// Creates a file MD5 hash filter (`md5:{v}`).
    pub fn md5(v: impl Into<String>) -> Self {
        Self::new(TagKind::Md5(v.into()))
    }

    /// Creates a content rating filter ([`Rating`], `rating:{r}`).
    pub fn rating(r: Rating) -> Self {
        Self::new(TagKind::Rating(r))
    }

    /// Creates an uploader username filter (`user:{u}`).
    pub fn owner(u: impl Into<String>) -> Self {
        Self::new(TagKind::Owner(u.into()))
    }

    /// Creates a source string filter (`source:{s}`).
    pub fn source(s: impl Into<String>) -> Self {
        Self::new(TagKind::Source(s.into()))
    }

    /// Creates a post score filter (`score:{op}{v}`).
    pub fn score(c: Comparison, v: i32) -> Self {
        Self::new(TagKind::Score(c, v))
    }

    /// Creates an image width filter in pixels (`width:{op}{v}`).
    pub fn width(c: Comparison, v: u32) -> Self {
        Self::new(TagKind::Width(c, v))
    }

    /// Creates an image height filter in pixels (`height:{op}{v}`).
    pub fn height(c: Comparison, v: u32) -> Self {
        Self::new(TagKind::Height(c, v))
    }

    /// Creates a result sort meta-tag (`sort:{field}:{order}`).
    pub fn sort(field: SortField, order: SortOrder) -> Self {
        Self::new(TagKind::Sort { field, order })
    }

    /// Creates a random sort meta-tag (`sort:random`).
    pub fn sort_random() -> Self {
        Self::new(TagKind::SortRandom { seed: None })
    }

    /// Creates a deterministic seeded random sort meta-tag (`sort:random:{seed}`).
    ///
    /// Recommended `seed` range on Gelbooru is `0` to `10_000`.
    pub fn sort_random_with_seed(seed: u32) -> Self {
        if seed > 10000 {
            log::warn!(
                "{}",
                crate::tr!("gelbooru-filter-random-seed-out-of-range", "seed" => seed)
            );
        }
        Self::new(TagKind::SortRandom { seed: Some(seed) })
    }
}

// String rendering
impl std::fmt::Display for SearchTag {
    /// Serializes the tag or meta-filter into a Gelbooru search query token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.negated {
            write!(f, "-")?;
        }

        match &self.kind {
            TagKind::General(t) => write!(f, "{}", t)?,
            TagKind::Exclude(t) => write!(f, "-{}", t)?,
            TagKind::Id(c, v) => write!(f, "id:{}{}", c, v)?,
            TagKind::Score(c, v) => write!(f, "score:{}{}", c, v)?,
            TagKind::Width(c, v) => write!(f, "width:{}{}", c, v)?,
            TagKind::Height(c, v) => write!(f, "height:{}{}", c, v)?,
            TagKind::Md5(v) => write!(f, "md5:{}", v)?,
            TagKind::Rating(r) => write!(f, "rating:{}", r.as_str().to_lowercase())?,
            TagKind::Owner(v) => write!(f, "user:{}", v)?,
            TagKind::Source(v) => write!(f, "source:{}", v)?,
            TagKind::Sort { field, order } => write!(f, "sort:{}:{}", field, order)?,
            TagKind::SortRandom { seed } => match seed {
                Some(s) => write!(f, "sort:random:{}", s)?,
                None => write!(f, "sort:random")?,
            },
        }

        if self.is_wildcard {
            write!(f, "*")?;
        }
        Ok(())
    }
}

#[cfg(all(test, feature = "experimental"))]
mod tests {
    use super::*;
    use crate::models::post::Post;

    #[test]
    fn unit_filters_id_cursor_helpers_preserve_opposite_bounds() {
        let base = PostFilters::new()
            .with_tags(&["1girl"])
            .with_filter(SearchTag::id(Comparison::GreaterOrEqual, 100))
            .with_filter(SearchTag::id(Comparison::Less, 9999))
            .with_page(250);

        let updated = base.with_id_less_than(5000);
        assert_eq!(updated.pid, Some(0));
        assert_eq!(
            updated.tags_query.as_deref(),
            Some("1girl id:>=100 id:<5000")
        );

        let upper_replaced = updated.with_id_less_or_equal(4500);
        assert_eq!(
            upper_replaced.tags_query.as_deref(),
            Some("1girl id:>=100 id:<=4500")
        );

        let lower_replaced = upper_replaced.with_id_greater_than(200);
        assert_eq!(
            lower_replaced.tags_query.as_deref(),
            Some("1girl id:<=4500 id:>200")
        );

        let lower_eq = lower_replaced.with_id_greater_or_equal(250);
        assert_eq!(
            lower_eq.tags_query.as_deref(),
            Some("1girl id:<=4500 id:>=250")
        );

        let reset = lower_eq.reset_offset_with_id(Comparison::Equal, 300);
        assert_eq!(
            reset.tags_query.as_deref(),
            Some("1girl id:<=4500 id:>=250 id:300")
        );
    }

    #[test]
    fn unit_filters_id_cursor_direction_and_next_cursor() {
        let default_f = PostFilters::new().with_tags(&["1girl"]);
        assert_eq!(default_f.id_cursor_direction(), Some(Comparison::Less));

        let desc_f = PostFilters::new().with_filter(SearchTag::sort(SortField::Id, SortOrder::Desc));
        assert_eq!(desc_f.id_cursor_direction(), Some(Comparison::Less));

        let asc_f = PostFilters::new().with_filter(SearchTag::sort(SortField::Id, SortOrder::Asc));
        assert_eq!(asc_f.id_cursor_direction(), Some(Comparison::Greater));

        let score_f =
            PostFilters::new().with_filter(SearchTag::sort(SortField::Score, SortOrder::Desc));
        assert_eq!(score_f.id_cursor_direction(), None);

        let rand_f = PostFilters::new().with_filter(SearchTag::sort_random());
        assert_eq!(rand_f.id_cursor_direction(), None);

        let posts = vec![
            Post {
                id: 500,
                ..Default::default()
            },
            Post {
                id: 420,
                ..Default::default()
            },
        ];
        let next = default_f.next_cursor_from_posts(&posts).unwrap();
        assert_eq!(next.pid, Some(0));
        assert_eq!(next.tags_query.as_deref(), Some("1girl id:<420"));
        assert_eq!(score_f.next_cursor_from_posts(&posts), None);
    }
}
