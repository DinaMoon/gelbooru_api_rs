//! System enums and sorting parameters for the Gelbooru API ([`Rating`][crate::api::enums::Rating], [`PostStatus`][crate::api::enums::PostStatus], [`SortField`][crate::api::enums::SortField], [`SortOrder`][crate::api::enums::SortOrder], [`TagSortField`][crate::api::enums::TagSortField]).
//!
//! This module provides strongly typed domain enums for filtering posts,
//! deserializing content ratings and statuses, and controlling search result ordering.
//!
//! Enums whose values are returned by the server in JSON/XML responses ([`Rating`][crate::api::enums::Rating] and [`PostStatus`][crate::api::enums::PostStatus])
//! are generated using the extensible `define_extensible_enum!` macro:
//! - By default, unknown server strings are safely preserved in `Other(String)`;
//! - When the `strict-schema` feature is enabled, the fallback variant is disabled for strict API schema auditing in tests.
//!
//! **Official documentation:** <https://gelbooru.com/index.php?page=wiki&s=view&id=18780>
//!
//! ### Quick Start
//!
//! ```rust
//! use gelbooru_api_rs::api::enums::{Rating, SortField, SortOrder};
//!
//! let rating = Rating::Safe;
//! assert_eq!(rating.as_str(), "safe");
//!
//! let order = SortOrder::Desc;
//! assert_eq!(format!("sort:{}:{}", SortField::Score, order), "sort:score:desc");
//! ```

/// Declarative macro for generating extensible string-backed enums (Extensible Enums).
///
/// Automates creation of strongly typed enums serialized to and deserialized from
/// Gelbooru API string values, ensuring backward compatibility with backend changes
/// and built-in resilience against unexpected schema drift.
///
/// ### 🚀 Key Features:
///
/// * **Production Resilience (Default):** when an unknown value is received from the server,
///   automatically deserializes it into `Other(String)`, preventing panics and application crashes.
/// * **Test Schema Auditing (`strict-schema`):** when `strict-schema` is enabled, the `Other`
///   fallback variant is compiled out and Serde returns a strict `unknown_variant` error,
///   allowing tests to immediately detect new values on Gelbooru or its forks.
/// * **Alias Support:** maps alternative spellings to a single canonical enum variant.
/// * **Default Variant (`#[default]`):** lets any variant be marked as the default,
///   automatically generating a [`Default`] implementation.
/// * **Zero-Copy & DRY:** generates `VARIANTS`, a unified `as_str()` method, and delegates
///   [`Display`][std::fmt::Display] and [`Serialize`] without duplicating string literals.
///
/// ### Syntax
///
/// ```rust,ignore
/// define_extensible_enum! {
///     $( #[$enum_meta:meta] )*
///     $vis:vis enum $Name:ident {
///         $(
///             $( #[$variant_meta:meta] )*
///             $( #[default] )?
///             $Variant:ident => ($canonical:literal $(, [$($alias:literal),* $(,)?])?),
///         )*
///     }
/// }
/// ```
///
/// ### Example
///
/// ```rust,ignore
/// define_extensible_enum! {
///     /// Content rating of a post.
///     pub enum ContentRating {
///         #[default]
///         General => ("general", ["GENERAL"]),
///         Safe => ("safe"),
///     }
/// }
///
/// assert_eq!(ContentRating::default(), ContentRating::General);
/// assert_eq!(ContentRating::General.as_str(), "general");
/// ```
macro_rules! define_extensible_enum {
    // -------------------------------------------------------------------------
    // Entry point: capture raw tokens and start step-by-step variant parsing
    // -------------------------------------------------------------------------
    (
        $( #[$enum_meta:meta] )*
        $vis:vis enum $name:ident {
            $(
                $( #[$($v_meta:tt)*] )*
                $variant:ident => ($canonical:literal $(, [$($alias:literal),* $(,)?])?),
            )* $(,)?
        }
    ) => {
        define_extensible_enum! {
            @parse_variants
            enum_meta = [ $( #[$enum_meta] )* ],
            vis = $vis,
            name = $name,
            variants_queue = [
                $(
                    (
                        raw_attrs = [ $( #[$($v_meta)*] )* ],
                        clean_variant_attrs = [],
                        variant = $variant,
                        canonical = $canonical,
                        aliases = [ $( $($alias),* )? ]
                    )
                )*
            ],
            variants_out = [],
            default_variant = None,
            as_str_arms = [],
            de_arms = [],
            variants_list = []
        }
    };

    // -------------------------------------------------------------------------
    // Case 1: #[default] attribute -> record default variant and strip #[default]
    // -------------------------------------------------------------------------
    (
        @parse_variants
        enum_meta = $enum_meta:tt,
        vis = $vis:vis,
        name = $name:ident,
        variants_queue = [
            (
                raw_attrs = [ #[default] $( #[$($rest:tt)*] )* ],
                clean_variant_attrs = $clean_attrs:tt,
                variant = $variant:ident,
                canonical = $canonical:literal,
                aliases = $aliases:tt
            )
            $( $tail:tt )*
        ],
        variants_out = $v_out:tt,
        default_variant = $old_def:tt,
        as_str_arms = $as_str_arms:tt,
        de_arms = $de_arms:tt,
        variants_list = $v_list:tt
    ) => {
        define_extensible_enum! {
            @parse_variants
            enum_meta = $enum_meta,
            vis = $vis,
            name = $name,
            variants_queue = [
                (
                    raw_attrs = [ $( #[$($rest)*] )* ],
                    clean_variant_attrs = $clean_attrs,
                    variant = $variant,
                    canonical = $canonical,
                    aliases = $aliases
                )
                $( $tail )*
            ],
            variants_out = $v_out,
            default_variant = (Some($variant)),
            as_str_arms = $as_str_arms,
            de_arms = $de_arms,
            variants_list = $v_list
        }
    };

    // -------------------------------------------------------------------------
    // Case 2: #[cfg(...)] attribute -> forward to enum, match arms, and VARIANTS list
    // -------------------------------------------------------------------------
    (
        @parse_variants
        enum_meta = $enum_meta:tt,
        vis = $vis:vis,
        name = $name:ident,
        variants_queue = [
            (
                raw_attrs = [ #[cfg($($cfg:tt)*)] $( #[$($rest:tt)*] )* ],
                clean_variant_attrs = [ $( #[$($clean:tt)*] )* ],
                variant = $variant:ident,
                canonical = $canonical:literal,
                aliases = $aliases:tt
            )
            $( $tail:tt )*
        ],
        variants_out = $v_out:tt,
        default_variant = $def:tt,
        as_str_arms = [ $( $as_str_arms:tt )* ],
        de_arms = [ $( $de_arms:tt )* ],
        variants_list = [ $( $v_list:tt )* ]
    ) => {
        define_extensible_enum! {
            @parse_variants
            enum_meta = $enum_meta,
            vis = $vis,
            name = $name,
            variants_queue = [
                (
                    raw_attrs = [ $( #[$($rest)*] )* ],
                    clean_variant_attrs = [ $( #[$($clean)*] )* #[cfg($($cfg)*)] ],
                    variant = $variant,
                    canonical = $canonical,
                    aliases = $aliases
                )
                $( $tail )*
            ],
            variants_out = $v_out,
            default_variant = $def,
            as_str_arms = [ $( $as_str_arms )* #[cfg($($cfg)*)] ],
            de_arms = [ $( $de_arms )* #[cfg($($cfg)*)] ],
            variants_list = [ $( $v_list )* #[cfg($($cfg)*)] ]
        }
    };

    // -------------------------------------------------------------------------
    // Case 3: Any other attribute (#[doc = "..."]) -> keep on the variant only
    // -------------------------------------------------------------------------
    (
        @parse_variants
        enum_meta = $enum_meta:tt,
        vis = $vis:vis,
        name = $name:ident,
        variants_queue = [
            (
                raw_attrs = [ #[$($attr:tt)*] $( #[$($rest:tt)*] )* ],
                clean_variant_attrs = [ $( #[$($clean:tt)*] )* ],
                variant = $variant:ident,
                canonical = $canonical:literal,
                aliases = $aliases:tt
            )
            $( $tail:tt )*
        ],
        variants_out = $v_out:tt,
        default_variant = $def:tt,
        as_str_arms = $as_str_arms:tt,
        de_arms = $de_arms:tt,
        variants_list = $v_list:tt
    ) => {
        define_extensible_enum! {
            @parse_variants
            enum_meta = $enum_meta,
            vis = $vis,
            name = $name,
            variants_queue = [
                (
                    raw_attrs = [ $( #[$($rest)*] )* ],
                    clean_variant_attrs = [ $( #[$($clean)*] )* #[$($attr)*] ],
                    variant = $variant,
                    canonical = $canonical,
                    aliases = $aliases
                )
                $( $tail )*
            ],
            variants_out = $v_out,
            default_variant = $def,
            as_str_arms = $as_str_arms,
            de_arms = $de_arms,
            variants_list = $v_list
        }
    };

    // -------------------------------------------------------------------------
    // Case 4: Current variant attributes parsed -> emit and advance to the next
    // -------------------------------------------------------------------------
    (
        @parse_variants
        enum_meta = $enum_meta:tt,
        vis = $vis:vis,
        name = $name:ident,
        variants_queue = [
            (
                raw_attrs = [],
                clean_variant_attrs = [ $( #[$($clean:tt)*] )* ],
                variant = $variant:ident,
                canonical = $canonical:literal,
                aliases = [ $( $alias:literal ),* ]
            )
            $( $tail:tt )*
        ],
        variants_out = [ $( $v_out:tt )* ],
        default_variant = $def:tt,
        as_str_arms = [ $( $as_str_arms:tt )* ],
        de_arms = [ $( $de_arms:tt )* ],
        variants_list = [ $( $v_list:tt )* ]
    ) => {
        define_extensible_enum! {
            @parse_variants
            enum_meta = $enum_meta,
            vis = $vis,
            name = $name,
            variants_queue = [ $( $tail )* ],
            variants_out = [ $( $v_out )* $( #[$($clean)*] )* $variant, ],
            default_variant = $def,
            as_str_arms = [ $( $as_str_arms )* Self::$variant => $canonical, ],
            de_arms = [ $( $de_arms )* $canonical $( | $alias )* => Ok(Self::$variant), ],
            variants_list = [ $( $v_list )* $canonical, ]
        }
    };

    // -------------------------------------------------------------------------
    // Base case: all variants processed -> emit generated code
    // -------------------------------------------------------------------------
    (
        @parse_variants
        enum_meta = [ $( #[$enum_meta:meta] )* ],
        vis = $vis:vis,
        name = $name:ident,
        variants_queue = [],
        variants_out = [ $( $v_out:tt )* ],
        default_variant = $default_variant:tt,
        as_str_arms = [ $( $as_str_arms:tt )* ],
        de_arms = [ $( $de_arms:tt )* ],
        variants_list = [ $( $v_list:tt )* ]
    ) => {
        // -------------------------------------------------------------------------
        // 1. Enum definition and its variants
        // -------------------------------------------------------------------------
        $( #[$enum_meta] )*
        #[derive(Debug, Clone, PartialEq, Eq)]
        $vis enum $name {
            $( $v_out )*
            /// Any other unknown or newly introduced backend variant (safety net for production).
            ///
            /// Automatically disabled when the `strict-schema` feature is enabled to catch schema drift in tests.
            /// If you construct `Other(...)` manually to send a request, the Gelbooru API may reject it.
            #[cfg(not(feature = "strict-schema"))]
            Other(String),
        }

        // -------------------------------------------------------------------------
        // 2. Default trait implementation (emitted only when #[default] was specified)
        // -------------------------------------------------------------------------
        define_extensible_enum! {
            @emit_default
            $name,
            $default_variant
        }

        // -------------------------------------------------------------------------
        // 3. Helper methods, constants, and canonical string mapping
        // -------------------------------------------------------------------------
        impl $name {
            /// List of all known canonical string representations of this enum's variants.
            pub const VARIANTS: &'static [&'static str] = &[
                $( $v_list )*
            ];

            /// Returns the static canonical string representation of this variant.
            #[inline]
            pub fn as_str(&self) -> &str {
                match self {
                    $( $as_str_arms )*
                    #[cfg(not(feature = "strict-schema"))]
                    Self::Other(s) => s.as_str(),
                }
            }
        }

        // -------------------------------------------------------------------------
        // 4. Serde deserialization with alias support and strict-schema switch
        // -------------------------------------------------------------------------
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                let s = String::deserialize(deserializer)?;
                match s.as_str() {
                    $( $de_arms )*
                    // Production mode: preserve unknown strings in Other for resilience
                    #[cfg(not(feature = "strict-schema"))]
                    _ => Ok(Self::Other(s)),
                    // Schema audit mode (strict-schema): return a strict Serde error
                    #[cfg(feature = "strict-schema")]
                    unknown => Err(serde::de::Error::unknown_variant(unknown, Self::VARIANTS)),
                }
            }
        }

        // -------------------------------------------------------------------------
        // 5. Serde serialization (delegates to canonical as_str)
        // -------------------------------------------------------------------------
        impl serde::Serialize for $name {
            #[inline]
            fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_str(self.as_str())
            }
        }

        // -------------------------------------------------------------------------
        // 6. Display implementation for convenient formatting and interpolation
        // -------------------------------------------------------------------------
        impl std::fmt::Display for $name {
            #[inline]
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };

    // -------------------------------------------------------------------------
    // Helper emitter for Default
    // -------------------------------------------------------------------------
    (
        @emit_default
        $name:ident,
        (Some($def_variant:ident))
    ) => {
        impl Default for $name {
            #[inline]
            fn default() -> Self {
                Self::$def_variant
            }
        }
    };

    (
        @emit_default
        $name:ident,
        None
    ) => {};
}

define_extensible_enum! {
    /// Content age rating for a Gelbooru post.
    ///
    /// Used both in the [`Post::rating`][crate::models::post::Post::rating] model field
    /// and when building the [`SearchTag::rating`][crate::api::filters::SearchTag::rating] search filter.
    ///
    /// When `strict-schema` is disabled, unknown values are preserved in `Other(String)`.
    pub enum Rating {
        /// General rating with no restrictions (`"general"`, default variant).
        #[default]
        General => ("general"),

        /// Sensitive content (mild ecchi/swimwear, `"sensitive"`).
        Sensitive => ("sensitive"),

        /// Questionable content (`"questionable"`).
        Questionable => ("questionable"),

        /// Explicit 18+ content (`"explicit"`).
        Explicit => ("explicit"),

        /// Safe rating (legacy/compatible alias; returns 0 results on modern Gelbooru where `General` is used, `"safe"`).
        Safe => ("safe"),
    }
}

define_extensible_enum! {
    /// Moderation and lifecycle status of a post in the Gelbooru database.
    ///
    /// Returned in the [`Post::status`][crate::models::post::Post::status] field.
    /// When `strict-schema` is disabled, unknown values are preserved in `Other(String)`.
    pub enum PostStatus {
        /// Post is awaiting moderator review (`"pending"`).
        Pending => ("pending"),

        /// Post is active and available in the public index (`"active"`, default variant).
        #[default]
        Active => ("active"),

        /// Post has been removed from the public catalog (`"deleted"`).
        Deleted => ("deleted"),
    }
}

define_extensible_enum! {
    /// Sort field for posts in the [`SearchTag::sort`][crate::api::filters::SearchTag::sort] search query.
    ///
    /// Generates a meta-tag of the form `sort:<field>:<order>` inside the `tags` query parameter.
    /// When `strict-schema` is disabled, unknown values are preserved in `Other(String)`.
    pub enum SortField {
        /// Sort by unique post identifier (`id`).
        Id => ("id"),
        /// Sort by user score/rating (`score`).
        Score => ("score"),
        /// Sort by content age rating (`rating`).
        Rating => ("rating"),
        /// Sort by uploader username (`user`).
        User => ("user"),
        /// Sort by source string (`source`).
        Source => ("source"),
        /// Sort by image width in pixels (`width`).
        Width => ("width"),
        /// Sort by image height in pixels (`height`).
        Height => ("height"),
        /// Sort by last updated timestamp (`updated`).
        Updated => ("updated"),
    }
}

define_extensible_enum! {
    /// Sort direction for query results (used for both posts and tags).
    ///
    /// When `strict-schema` is disabled, unknown values are preserved in `Other(String)`.
    pub enum SortOrder {
        /// Ascending order (`asc`).
        Asc => ("asc"),
        /// Descending order (`desc`).
        Desc => ("desc"),
    }
}

define_extensible_enum! {
    /// Sort field for tag listings in [`TagFilters::with_sorting`][crate::api::filters::TagFilters::with_sorting].
    ///
    /// When `strict-schema` is disabled, unknown values are preserved in `Other(String)`.
    pub enum TagSortField {
        /// Sort by tag creation/update date (`date`).
        Date => ("date"),
        /// Sort by number of posts using this tag (`count`).
        Count => ("count"),
        /// Sort alphabetically by tag name (`name`).
        Name => ("name"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_enums_known_variants_round_trip() {
        let rating: Rating = serde_json::from_str(r#""sensitive""#).unwrap();
        assert_eq!(rating, Rating::Sensitive);
        assert_eq!(serde_json::to_string(&rating).unwrap(), r#""sensitive""#);

        let status: PostStatus = serde_json::from_str(r#""active""#).unwrap();
        assert_eq!(status, PostStatus::Active);
        assert_eq!(serde_json::to_string(&status).unwrap(), r#""active""#);
    }

    #[cfg(not(feature = "strict-schema"))]
    #[test]
    fn unit_enums_unknown_variant_falls_back_to_other() {
        let rating: Rating = serde_json::from_str(r#""ultra_safe""#).unwrap();
        assert_eq!(rating, Rating::Other("ultra_safe".to_string()));
        assert_eq!(rating.as_str(), "ultra_safe");

        let status: PostStatus = serde_json::from_str(r#""archived""#).unwrap();
        assert_eq!(status, PostStatus::Other("archived".to_string()));
        assert_eq!(status.as_str(), "archived");
    }

    #[cfg(feature = "strict-schema")]
    #[test]
    fn unit_enums_unknown_variant_fails_under_strict_schema() {
        let err_rating = serde_json::from_str::<Rating>(r#""ultra_safe""#).unwrap_err();
        assert!(err_rating.to_string().contains("unknown variant"));

        let err_status = serde_json::from_str::<PostStatus>(r#""archived""#).unwrap_err();
        assert!(err_status.to_string().contains("unknown variant"));
    }
}
