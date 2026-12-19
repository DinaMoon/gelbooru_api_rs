//! # 🧪 Integration Test Suite for Data Structure Fidelity (Fidelity Round-Trip Tests)
//!
//! This test suite is the core guarantee for backward compatibility and strict
//! serialization/deserialization auditing in `gelbooru_api_rs`.
//!
//! ### Module Responsibilities:
//!
//! 1. **Fidelity Round-Trip Verification:**
//!    - Loads reference static JSON fixtures (`tests/fixtures/**/*.json`) captured from the live Gelbooru API;
//!    - Parses raw JSON into strongly typed Rust DTO models ([`GelbooruResponse`][gelbooru_api_rs::models::common::GelbooruResponse], [`Post`][gelbooru_api_rs::models::post::Post]);
//!    - Re-serializes parsed structs back into [`serde_json::Value`];
//!    - Compares original and re-serialized JSON via [`common::normalize_json_nulls`]
//!      and [`common::assert_json_fidelity`].
//!
//! 2. **Bidirectional XML Serialization Check:**
//!    Verifies exporting [`GelbooruResponse::to_xml`][gelbooru_api_rs::models::common::GelbooruResponse::to_xml]
//!    into valid tree-structured XML markup.
//!
//! 3. **Filter Query String Generation Validation:**
//!    Verifies URL-encoding of [`TagFilters`] and [`PostFilters`][gelbooru_api_rs::api::filters::PostFilters].
//!
//! **Test environment helpers:** [`common`][crate::common].

mod common;

use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
use gelbooru_api_rs::api::filters::TagFilters;
use gelbooru_api_rs::models::common::GelbooruResponse;
use gelbooru_api_rs::models::post::Post;
use gelbooru_api_rs::models::tag::{AutocompleteResult, Tag};
use serde_json::Value;

/// Fidelity Round-Trip test for reference post `12582330`.
///
/// Loads `posts/post_12582330.json`, checks key fields of [`Post`],
/// and compares the re-serialized JSON against the original fixture.
#[tokio::test]
async fn it_test_post_deserialization_full_coverage() {
    common::setup();

    let test_id = 12582330;
    let filename = format!("posts/post_{}.json", test_id);

    // 1. Load saved fixture
    let raw_json: Value = common::load_json(&filename).await;

    // 2. Deserialize
    let response: GelbooruResponse<Post> =
        serde_json::from_value(raw_json.clone()).expect("Failed to deserialize GelbooruResponse");

    assert!(
        !response.data.is_empty(),
        "Response data should not be empty"
    );
    let post = &response.data[0];

    // 3. Field assertions
    assert_eq!(post.id, test_id);
    assert_eq!(post.owner.as_deref().unwrap_or(""), "danbooru");
    assert!(post.created_at.is_some());
    assert!(post.width > 0);
    assert!(post.height > 0);
    assert!(!post.tags.is_empty(), "Tags must be parsed into Vec");

    // 4. Full mirror comparison (Round-Trip Fidelity)
    let reserialized_json =
        serde_json::to_value(&response).expect("Failed to reserialize GelbooruResponse<Post>");

    common::assert_json_fidelity(
        raw_json,
        reserialized_json,
        "Mismatch detected! Original JSON for post 12582330 and re-serialized output differ.",
    );

    println!("✅ Fidelity test for post {} passed!", test_id);
}

/// Fidelity Round-Trip test covering all stored filter JSON fixtures.
///
/// Iterates through all 11 fixtures in `tests/fixtures/filters/` and verifies
/// 100% serialization reversibility via [`common::assert_json_fidelity`].
#[tokio::test]
async fn it_test_all_stored_filters() {
    common::setup();

    let filter_files = vec![
        "height_filter",
        "id_filter",
        "md5_filter",
        "owner_filter",
        "rating_filter",
        "score_filter",
        "sort_filter",
        "sort_random_filter",
        "sort_random_seed_filter",
        "source_filter",
        "width_filter",
    ];

    for name in filter_files {
        let filename = format!("filters/{}.json", name);
        let raw_json: Value = common::load_json(&filename).await;
        let res: GelbooruResponse<Post> = serde_json::from_value(raw_json.clone())
            .unwrap_or_else(|e| panic!("Failed to deserialize fixture {}: {}", name, e));

        assert!(
            !res.data.is_empty(),
            "Fixture {} must contain at least one post",
            name
        );

        let reserialized_json = serde_json::to_value(&res)
            .unwrap_or_else(|e| panic!("Failed to re-serialize fixture {}: {}", name, e));

        common::assert_json_fidelity(
            raw_json,
            reserialized_json,
            &format!("JSON Fidelity mismatch detected in fixture {}", name),
        );
    }

    println!("✅ All 11 stored filter fixtures passed full Fidelity Round-Trip!");
}

/// Fidelity test for [`GelbooruResponse<Tag>`] and [`AutocompleteResult`].
#[tokio::test]
async fn it_test_tag_and_autocomplete_fidelity() {
    common::setup();

    let raw_tags_json = serde_json::json!({
        "@attributes": {
            "limit": 100,
            "offset": 0,
            "count": 1
        },
        "tag": [
            {
                "id": 2349,
                "name": "1girl",
                "count": 5123456,
                "type": 0,
                "ambiguous": 0
            }
        ]
    });

    let tags_resp: GelbooruResponse<Tag> =
        serde_json::from_value(raw_tags_json.clone()).expect("Failed to parse Tag response");
    assert_eq!(tags_resp.data.len(), 1);
    assert_eq!(tags_resp.data[0].name, "1girl");

    let reserialized_tags =
        serde_json::to_value(&tags_resp).expect("Failed to serialize GelbooruResponse<Tag>");
    common::assert_json_fidelity(
        raw_tags_json,
        reserialized_tags,
        "JSON Fidelity mismatch for GelbooruResponse<Tag>!",
    );

    let raw_auto_json = serde_json::json!([
        {
            "label": "1girl (5123456)",
            "value": "1girl",
            "type": "tag",
            "post_count": "5123456",
            "category": "general"
        }
    ]);

    let auto_list: Vec<AutocompleteResult> =
        serde_json::from_value(raw_auto_json.clone()).expect("Failed to parse AutocompleteResult");
    let reserialized_auto =
        serde_json::to_value(&auto_list).expect("Failed to serialize Vec<AutocompleteResult>");
    common::assert_json_fidelity(
        raw_auto_json,
        reserialized_auto,
        "JSON Fidelity mismatch for Vec<AutocompleteResult>!",
    );
}

/// Tests exporting a post response to formatted XML via [`GelbooruResponse::to_xml`].
#[tokio::test]
async fn it_test_xml_export_ok() {
    common::setup();

    let response: GelbooruResponse<Post> = common::load_json("posts/post_12582330.json").await;
    let xml = response.to_xml().to_string();

    assert!(xml.contains("<posts "));
    assert!(xml.contains("limit=\"1\""));
    assert!(xml.contains("<post>"));
    assert!(xml.contains("<id>12582330</id>"));
    assert!(xml.contains("<post_locked>0</post_locked>"));
    assert!(xml.contains("</post>"));
    assert!(xml.contains("</posts>"));
}

/// Tests URL query string generation for [`TagFilters`].
#[test]
fn test_tag_filters_query_generation() {
    let filters = TagFilters::new()
        .with_names(&["1girl", "cat_ears"])
        .with_sorting(TagSortField::Count)
        .with_order(SortOrder::Desc)
        .with_limit(10)
        .with_after_id(500);

    let query_string = serde_urlencoded::to_string(&filters).expect("Serialization failed");

    assert!(query_string.contains("names=1girl+cat_ears"));
    assert!(query_string.contains("orderby=count"));
    assert!(query_string.contains("order=desc"));
    assert!(query_string.contains("limit=10"));
    assert!(query_string.contains("after_id=500"));
}
