#![cfg(feature = "mcp")]
//! Comprehensive offline integration test suite for the built-in MCP server.
//!
//! Spawns a local HTTP mock server on [`tokio::net::TcpListener`] serving
//! reference fixtures from `tests/fixtures/**` and synthetic Gelbooru API/CDN
//! responses, verifying 100% coverage of all routes, filters, XML export,
//! pagination, media downloads, and client configuration via
//! [`GelbooruMcpServer::call_tool`] and the line-delimited JSON-RPC `serve_io` transport.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use gelbooru_api_rs::GelbooruClient;
use gelbooru_api_rs::mcp::CallToolResult;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// Record of an incoming HTTP request used to verify routing, query params, and headers.
#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    target: String,
    referer: Option<String>,
}

/// Reads a JSON fixture from `tests/fixtures/...` into a [`Value`].
fn fixture_json(rel_path: &str) -> Value {
    let full = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(rel_path);
    let raw = std::fs::read_to_string(&full)
        .unwrap_or_else(|e| panic!("Failed to read fixture {full:?}: {e}"));
    serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("Invalid JSON in fixture {full:?}: {e}"))
}

/// Parses a URL query string into a map of key -> decoded value.
fn parse_query_params(target: &str) -> HashMap<String, String> {
    let Some((_, qs)) = target.split_once('?') else {
        return HashMap::new();
    };
    url::form_urlencoded::parse(qs.as_bytes())
        .into_owned()
        .collect()
}

/// Parses an HTTP/1.1 request from a TCP stream.
async fn read_http_request(
    stream: &mut tokio::net::TcpStream,
) -> Option<(String, String, HashMap<String, String>)> {
    let mut buf = Vec::with_capacity(4096);
    let mut temp = [0u8; 4096];

    let header_end = loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        let n = stream.read(&mut temp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&temp[..n]);
    };

    let header_text = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    Some((method, target, headers))
}

/// Spawns a local HTTP mock server for Gelbooru API + CDN, returning the base URL and request log.
async fn spawn_mock_api() -> (String, Arc<Mutex<Vec<RecordedRequest>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let recorded_clone = recorded.clone();
    let base_for_routes = base_url.clone();

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let log_ref = recorded_clone.clone();
            let base_ref = base_for_routes.clone();
            tokio::spawn(async move {
                let Some((method, target, headers)) = read_http_request(&mut stream).await else {
                    return;
                };

                let referer = headers.get("referer").cloned();
                log_ref.lock().unwrap().push(RecordedRequest {
                    method: method.clone(),
                    target: target.clone(),
                    referer,
                });

                let (status, content_type, resp_body) =
                    route_mock_response(&method, &target, &base_ref);

                let response_head = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    resp_body.len()
                );
                let _ = stream.write_all(response_head.as_bytes()).await;
                let _ = stream.write_all(&resp_body).await;
                let _ = stream.flush().await;
            });
        }
    });

    (base_url, recorded)
}

/// Router for local mock server responses.
fn route_mock_response(
    method: &str,
    target: &str,
    base_url: &str,
) -> (&'static str, &'static str, Vec<u8>) {
    let ok_json = "application/json";
    let path = target.split('?').next().unwrap_or(target);
    let params = parse_query_params(target);

    if method == "GET" && path == "/cdn/original.jpg" {
        return ("200 OK", "image/jpeg", b"FAKE_JPEG_ORIGINAL_BYTES_12345".to_vec());
    }
    if method == "GET" && path == "/cdn/sample.jpg" {
        return ("200 OK", "image/jpeg", b"FAKE_JPEG_SAMPLE_BYTES_678".to_vec());
    }
    if method == "GET" && path == "/cdn/preview.jpg" {
        return ("200 OK", "image/jpeg", b"FAKE_JPEG_PREVIEW_BYTES_90".to_vec());
    }
    if method == "GET" && path == "/cdn/html_stub.jpg" {
        return ("200 OK", "image/jpeg", b"<!DOCTYPE html><html>Blocked</html>".to_vec());
    }

    if method != "GET" || path != "/index.php" {
        return (
            "404 Not Found",
            ok_json,
            format!(r#"{{"error":"Unexpected mock route: {method} {path}"}}"#).into_bytes(),
        );
    }

    match params.get("page").map(String::as_str) {
        Some("autocomplete2") => {
            let term = params.get("term").map(String::as_str).unwrap_or("1girl");
            let limit: usize = params
                .get("limit")
                .and_then(|s| s.parse().ok())
                .unwrap_or(10);
            let mut items = vec![
                json!({
                    "label": format!("{term} (5000000)"),
                    "value": term,
                    "type": "tag",
                    "post_count": "5000000",
                    "category": "general"
                }),
                json!({
                    "label": format!("{term}_solo (1200000)"),
                    "value": format!("{term}_solo"),
                    "type": "tag",
                    "post_count": "1200000",
                    "category": "general"
                }),
            ];
            items.truncate(limit);
            ("200 OK", ok_json, serde_json::to_vec(&items).unwrap())
        }
        Some("dapi") => match (
            params.get("s").map(String::as_str),
            params.get("q").map(String::as_str),
        ) {
            (Some("tag"), Some("index")) => {
                let body = json!({
                    "@attributes": { "limit": 100, "offset": 0, "count": 2 },
                    "tag": [
                        {
                            "id": 2349,
                            "name": "1girl",
                            "count": 5123456,
                            "type": 0,
                            "ambiguous": 0
                        },
                        {
                            "id": 4123,
                            "name": "cat_ears",
                            "count": 412000,
                            "type": 0,
                            "ambiguous": 0
                        }
                    ]
                });
                ("200 OK", ok_json, serde_json::to_vec(&body).unwrap())
            }
            (Some("post"), Some("index")) => {
                let tags = params.get("tags").map(String::as_str).unwrap_or("");
                let pid: u32 = params.get("pid").and_then(|s| s.parse().ok()).unwrap_or(0);
                let limit: u32 = params
                    .get("limit")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(100);

                // Emulate the Gelbooru offset wall ("Too deep") when offset > 1000
                if pid.saturating_mul(limit) > 1000 {
                    return ("200 OK", "text/plain", b"Too deep! You cannot go beyond 1000 posts.".to_vec());
                }

                // CDN HTML stub scenario for post 999999
                if params.get("id").map(String::as_str) == Some("999999") {
                    let mut fixture = fixture_json("posts/post_12582330.json");
                    fixture["post"][0]["id"] = json!(999999);
                    fixture["post"][0]["file_url"] = json!(format!("{base_url}/cdn/html_stub.jpg"));
                    return ("200 OK", ok_json, serde_json::to_vec(&fixture).unwrap());
                }

                // Single-post lookup for 12582330: rewrite CDN URLs to the local mock
                if params.get("id").map(String::as_str) == Some("12582330") {
                    let mut fixture = fixture_json("posts/post_12582330.json");
                    fixture["post"][0]["file_url"] = json!(format!("{base_url}/cdn/original.jpg"));
                    fixture["post"][0]["sample_url"] = json!(format!("{base_url}/cdn/sample.jpg"));
                    fixture["post"][0]["preview_url"] = json!(format!("{base_url}/cdn/preview.jpg"));
                    return ("200 OK", ok_json, serde_json::to_vec(&fixture).unwrap());
                }

                // Multi-page scenario for testing offset wall bypass and PostPaginator
                if tags.contains("paginate_case") || tags.contains("bypass_case") {
                    let base_post = fixture_json("posts/post_12582330.json")["post"][0].clone();
                    let base_id = if let Some(tok) =
                        tags.split_whitespace().find(|t| t.starts_with("id:<"))
                    {
                        if let Some(raw_pivot) = tok.strip_prefix("id:<=") {
                            raw_pivot.parse::<u64>().unwrap_or(5000)
                        } else if let Some(raw_pivot) = tok.strip_prefix("id:<") {
                            raw_pivot.parse::<u64>().unwrap_or(5000).saturating_sub(1)
                        } else {
                            5000
                        }
                    } else {
                        5000
                    };
                    let start_id = base_id.saturating_sub(u64::from(pid) * u64::from(limit));

                    let mut posts = Vec::new();
                    let min_id = if tags.contains("paginate_case") { 4980 } else { 1 };
                    for i in 0..limit {
                        let id = start_id.saturating_sub(u64::from(i));
                        if id < min_id {
                            break;
                        }
                        let mut p = base_post.clone();
                        p["id"] = json!(id);
                        posts.push(p);
                    }
                    let resp = json!({
                        "@attributes": { "limit": limit, "offset": pid * limit, "count": 21 },
                        "post": posts
                    });
                    return ("200 OK", ok_json, serde_json::to_vec(&resp).unwrap());
                }

                // Default response for any post search filter (based on the real fixture)
                let mut fixture = fixture_json("posts/post_12582330.json");
                fixture["post"][0]["file_url"] = json!(format!("{base_url}/cdn/original.jpg"));
                fixture["post"][0]["sample_url"] = json!(format!("{base_url}/cdn/sample.jpg"));
                fixture["post"][0]["preview_url"] = json!(format!("{base_url}/cdn/preview.jpg"));
                ("200 OK", ok_json, serde_json::to_vec(&fixture).unwrap())
            }
            _ => ("404 Not Found", ok_json, br#"{"error":"Unknown dapi route"}"#.to_vec()),
        },
        _ => ("404 Not Found", ok_json, br#"{"error":"Unknown page"}"#.to_vec()),
    }
}

/// Extracts parsed JSON from a successful [`CallToolResult`].
fn unwrap_ok_json(res: CallToolResult, label: &str) -> Value {
    assert_ne!(
        res.is_error,
        Some(true),
        "Expected successful call for '{label}', got error: {:?}",
        res.content
    );
    let text = &res.content[0]
        .as_text()
        .unwrap_or_else(|| panic!("Expected text content block in response for '{label}'"))
        .text;
    serde_json::from_str(text)
        .unwrap_or_else(|e| panic!("Invalid JSON in response for '{label}': {e}\n{text}"))
}

/// Creates a test client connected to the mock server without rate-limiter delays.
fn mock_client(base_url: &str) -> GelbooruClient {
    GelbooruClient::builder()
        .with_base_url(base_url)
        .clear_limits()
        .with_max_retries(0)
        .build()
}

/// Tests 100% of Gelbooru MCP tools: posts, filters, XML, paginator, tags, media, and client.
#[tokio::test]
async fn it_mcp_gelbooru_full_coverage_ok() {
    let (base_url, recorded) = spawn_mock_api().await;
    let temp_dir = std::env::temp_dir().join(format!("gelbooru_mcp_it_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    let server = mock_client(&base_url)
        .mcp_builder()
        .with_allowed_dir(&temp_dir)
        .build();

    // 1. posts_search: all filter kinds and formats (JSON and XML)
    let search_json = unwrap_ok_json(
        server
            .call_tool(
                "posts_search",
                json!({
                    "tags": ["1girl", "clouds"],
                    "exclude_tags": ["blue_sky"],
                    "rating": "safe",
                    "exclude_rating": "explicit",
                    "md5": "d87cb40c9d9aa4a592970ffaf026e521",
                    "owner": "danbooru",
                    "source": "pixiv",
                    "sort_field": "score",
                    "sort_order": "desc",
                    "filters": [
                        { "kind": "width", "comparison": ">=", "number": 1920 },
                        { "kind": "height", "comparison": "<=", "number": 4000 },
                        { "kind": "score", "comparison": ">", "number": 10 },
                        { "kind": "general", "value": "cat", "wildcard": true, "negated": true }
                    ],
                    "limit": 10,
                    "page": 0
                }),
            )
            .await,
        "posts_search(full_filters)",
    );
    assert_eq!(search_json["count"], 1);
    let tags_query = search_json["tags_query"].as_str().unwrap();
    assert!(tags_query.contains("1girl clouds -blue_sky rating:safe -rating:explicit"));
    assert!(tags_query.contains("md5:d87cb40c9d9aa4a592970ffaf026e521"));
    assert!(tags_query.contains("user:danbooru source:pixiv sort:score:desc"));
    assert!(tags_query.contains("width:>=1920 height:<=4000 score:>10 -cat*"));

    // Verify sort_random and XML export
    let search_xml = unwrap_ok_json(
        server
            .call_tool(
                "posts_search",
                json!({
                    "tags": ["landscape"],
                    "sort_random_seed": 42,
                    "format": "xml"
                }),
            )
            .await,
        "posts_search(xml)",
    );
    assert_eq!(search_xml["format"], "xml");
    assert_eq!(search_xml["tags_query"], "landscape sort:random:42");
    assert!(search_xml["xml"].as_str().unwrap().contains("<posts "));

    // 2. posts_get (JSON and XML)
    let post_json = unwrap_ok_json(
        server
            .call_tool("posts_get", json!({ "id": 12_582_330 }))
            .await,
        "posts_get(json)",
    );
    assert_eq!(post_json["id"], 12_582_330);

    let post_xml = unwrap_ok_json(
        server
            .call_tool("posts_get", json!({ "id": 12_582_330, "format": "xml" }))
            .await,
        "posts_get(xml)",
    );
    assert_eq!(post_xml["format"], "xml");
    assert!(post_xml["xml"].as_str().unwrap().contains("<id>12582330</id>"));

    // 3. Experimental offset wall bypass and posts_paginate
    #[cfg(feature = "experimental")]
    {
        // Verify offset wall bypass at deep page in posts_search
        // (lower offset_limit first to guarantee a cursor jump)
        unwrap_ok_json(
            server
                .call_tool("client_configure", json!({ "offset_limit": 1000 }))
                .await,
            "client_configure(offset_limit=1000)",
        );

        let deep_search = unwrap_ok_json(
            server
                .call_tool(
                    "posts_search",
                    json!({
                        "tags": ["bypass_case"],
                        "limit": 5,
                        "page": 250
                    }),
                )
                .await,
            "posts_search(offset_bypass)",
        );
        assert_eq!(deep_search["count"], 5);
        assert!(deep_search["next_cursor"].is_object());

        // Sequential pagination via posts_paginate (fetch 2 pages of 5 posts)
        let paginated = unwrap_ok_json(
            server
                .call_tool(
                    "posts_paginate",
                    json!({
                        "tags": ["paginate_case"],
                        "limit": 5,
                        "max_pages": 2,
                        "cursor_comparison": "<=",
                        "cursor_id": 5000
                    }),
                )
                .await,
            "posts_paginate",
        );
        assert_eq!(paginated["pages_fetched"], 2);
        assert_eq!(paginated["count"], 10);
        assert_eq!(paginated["finished"], false);
        assert_eq!(paginated["last_post_id"], 4991);
        assert_eq!(paginated["next_cursor"]["comparison"], "<");
        assert_eq!(paginated["next_cursor"]["pivot_id"], 4991);
    }

    // 4. tags_search and tags_autocomplete
    let tags_json = unwrap_ok_json(
        server
            .call_tool(
                "tags_search",
                json!({
                    "names": ["1girl", "cat_ears"],
                    "name_pattern": "%girl%",
                    "orderby": "count",
                    "order": "desc",
                    "limit": 10,
                    "after_id": 100
                }),
            )
            .await,
        "tags_search(json)",
    );
    assert_eq!(tags_json["count"], 2);
    assert_eq!(tags_json["tags"][0]["name"], "1girl");

    let tags_xml = unwrap_ok_json(
        server
            .call_tool("tags_search", json!({ "name": "1girl", "format": "xml" }))
            .await,
        "tags_search(xml)",
    );
    assert!(tags_xml["xml"].as_str().unwrap().contains("<tags "));

    // Verify tags_search query string on the mock server
    {
        let reqs = recorded.lock().unwrap();
        let last_tag_req = reqs
            .iter()
            .rev()
            .find(|r| r.target.contains("s=tag"))
            .unwrap();
        let qp = parse_query_params(&last_tag_req.target);
        assert_eq!(qp.get("name").map(String::as_str), Some("1girl"));
    }

    let auto = unwrap_ok_json(
        server
            .call_tool("tags_autocomplete", json!({ "term": "1girl", "limit": 2 }))
            .await,
        "tags_autocomplete",
    );
    assert_eq!(auto["total"], 2);
    assert_eq!(auto["suggestions"][0]["value"], "1girl");

    // 5. posts_download (download_base64, save_file, save_post, HTML stub, and size limit)
    for (variant, expected) in [
        ("original", b"FAKE_JPEG_ORIGINAL_BYTES_12345".as_slice()),
        ("sample", b"FAKE_JPEG_SAMPLE_BYTES_678".as_slice()),
        ("preview", b"FAKE_JPEG_PREVIEW_BYTES_90".as_slice()),
    ] {
        let dl = unwrap_ok_json(
            server
                .call_tool(
                    "posts_download",
                    json!({
                        "action": "download_base64",
                        "post_id": 12_582_330,
                        "variant": variant
                    }),
                )
                .await,
            variant,
        );
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(dl["data_base64"].as_str().unwrap())
            .unwrap();
        assert_eq!(decoded, expected);
    }

    // Verify Referer header and HTTP method when downloading from CDN
    {
        let reqs = recorded.lock().unwrap();
        let cdn_req = reqs
            .iter()
            .find(|r| r.target.starts_with("/cdn/original.jpg"))
            .unwrap();
        assert_eq!(cdn_req.method, "GET");
        assert_eq!(cdn_req.referer.as_deref(), Some("https://gelbooru.com/"));
    }

    // Verify HTML stub rejection from CDN
    let html_err = server
        .call_tool(
            "posts_download",
            json!({ "action": "download_base64", "post_id": 999_999 }),
        )
        .await;
    assert_eq!(html_err.is_error, Some(true));
    assert!(
        html_err.content[0]
            .as_text()
            .unwrap()
            .text
            .contains("GELBOORU_CDN_RETURNED_HTML")
    );

    // Verify save_file within the allowed_dir sandbox
    let save_res = unwrap_ok_json(
        server
            .call_tool(
                "posts_download",
                json!({
                    "action": "save_file",
                    "post_id": 12_582_330,
                    "variant": "sample",
                    "path": "nested/sample_12582330.jpg"
                }),
            )
            .await,
        "posts_download(save_file)",
    );
    assert_eq!(save_res["saved"], true);
    assert_eq!(
        std::fs::read(temp_dir.join("nested/sample_12582330.jpg")).unwrap(),
        b"FAKE_JPEG_SAMPLE_BYTES_678"
    );

    // Verify save_post (download feature) and local cache hit on second call
    #[cfg(feature = "download")]
    {
        let first_save = unwrap_ok_json(
            server
                .call_tool(
                    "posts_download",
                    json!({
                        "action": "save_post",
                        "post_id": 12_582_330,
                        "dir": "downloader_cache"
                    }),
                )
                .await,
            "posts_download(save_post #1)",
        );
        assert_eq!(first_save["saved"], true);
        assert_eq!(first_save["is_new"], true);
        assert!(
            temp_dir
                .join("downloader_cache/d87cb40c9d9aa4a592970ffaf026e521.jpg")
                .exists()
        );

        let second_save = unwrap_ok_json(
            server
                .call_tool(
                    "posts_download",
                    json!({
                        "action": "save_post",
                        "post_id": 12_582_330,
                        "dir": "downloader_cache"
                    }),
                )
                .await,
            "posts_download(save_post #2)",
        );
        assert_eq!(second_save["is_new"], false);
    }

    // Verify save_file denial when allow_file_io = false and max_download_bytes limit
    let strict_server = mock_client(&base_url)
        .mcp_builder()
        .with_max_download_bytes(Some(8))
        .build();
    let too_big = strict_server
        .call_tool(
            "posts_download",
            json!({ "action": "download_base64", "post_id": 12_582_330 }),
        )
        .await;
    assert_eq!(too_big.is_error, Some(true));
    assert!(
        too_big.content[0]
            .as_text()
            .unwrap()
            .text
            .contains("max_download_bytes")
    );

    let denied_io = strict_server
        .call_tool(
            "posts_download",
            json!({
                "action": "save_file",
                "post_id": 12_582_330,
                "path": "denied.jpg"
            }),
        )
        .await;
    assert_eq!(denied_io.is_error, Some(true));
    assert!(
        denied_io.content[0]
            .as_text()
            .unwrap()
            .text
            .contains("allow_file_io = false")
    );

    // 6. client_status and client_configure (including actual api_key/user_id injection)
    let configured = unwrap_ok_json(
        server
            .call_tool(
                "client_configure",
                json!({
                    "api_key": "secret_key_777",
                    "user_id": "998877",
                    "requests_per_second": 20,
                    "requests_per_minute": 300,
                    "timeout_secs": 15,
                    "max_response_size": 1048576
                }),
            )
            .await,
        "client_configure",
    );
    assert_eq!(configured["authenticated"], true);
    assert_eq!(configured["user_id"], "998877");
    assert_eq!(configured["api_key_masked"], true);
    assert!(configured.get("api_key").is_none());
    assert_eq!(configured["max_response_size"], 1_048_576);

    // Perform a request after configuring auth and verify GelbooruHook attached credentials
    unwrap_ok_json(
        server
            .call_tool("posts_get", json!({ "id": 12_582_330 }))
            .await,
        "posts_get(with_auth)",
    );
    {
        let reqs = recorded.lock().unwrap();
        let last_post_req = reqs
            .iter()
            .rev()
            .find(|r| r.target.contains("s=post"))
            .unwrap();
        let qp = parse_query_params(&last_post_req.target);
        assert_eq!(qp.get("api_key").map(String::as_str), Some("secret_key_777"));
        assert_eq!(qp.get("user_id").map(String::as_str), Some("998877"));
        assert_eq!(qp.get("json").map(String::as_str), Some("1"));
    }

    // Clear auth and verify via client_status
    let cleared = unwrap_ok_json(
        server
            .call_tool("client_configure", json!({ "clear_auth": true }))
            .await,
        "client_configure(clear_auth)",
    );
    assert_eq!(cleared["authenticated"], false);
    assert!(cleared["user_id"].is_null());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

/// Tests end-to-end JSON-RPC tool invocation over `serve_io` using `tokio::io::duplex`.
#[tokio::test]
async fn it_mcp_wire_call_tool_end_to_end_ok() {
    let (base_url, _) = spawn_mock_api().await;
    let server = mock_client(&base_url)
        .mcp_builder()
        .with_tool_prefix("gb_")
        .build();

    let (client_read, server_write) = tokio::io::duplex(64 * 1024);
    let (server_read, mut client_write) = tokio::io::duplex(64 * 1024);
    let handle = tokio::spawn(async move { server.serve_io(server_read, server_write).await });

    let mut reader = BufReader::new(client_read).lines();

    // 1. initialize + initialized
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "it-client", "version": "1.0" }
        }
    });
    client_write
        .write_all(format!("{init_req}\n").as_bytes())
        .await
        .unwrap();
    client_write.flush().await.unwrap();
    let _ = reader.next_line().await.unwrap().unwrap();

    client_write
        .write_all(
            format!(
                "{}\n",
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    client_write.flush().await.unwrap();

    // 2. Call gb_posts_get over JSON-RPC
    let call_post = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "gb_posts_get",
            "arguments": { "id": 12_582_330 }
        }
    });
    client_write
        .write_all(format!("{call_post}\n").as_bytes())
        .await
        .unwrap();
    client_write.flush().await.unwrap();

    let post_line = reader.next_line().await.unwrap().unwrap();
    let post_resp: Value = serde_json::from_str(&post_line).unwrap();
    assert_eq!(post_resp["id"], 2);
    assert_ne!(post_resp["result"]["isError"], true);
    let post_payload: Value =
        serde_json::from_str(post_resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(post_payload["id"], 12_582_330);

    // 3. Call gb_tags_autocomplete over JSON-RPC
    let call_auto = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "gb_tags_autocomplete",
            "arguments": { "term": "1girl", "limit": 1 }
        }
    });
    client_write
        .write_all(format!("{call_auto}\n").as_bytes())
        .await
        .unwrap();
    client_write.flush().await.unwrap();

    let auto_line = reader.next_line().await.unwrap().unwrap();
    let auto_resp: Value = serde_json::from_str(&auto_line).unwrap();
    assert_eq!(auto_resp["id"], 3);
    let auto_payload: Value =
        serde_json::from_str(auto_resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(auto_payload["total"], 1);

    // 4. Call gb_client_status over JSON-RPC
    let call_status = json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "gb_client_status",
            "arguments": {}
        }
    });
    client_write
        .write_all(format!("{call_status}\n").as_bytes())
        .await
        .unwrap();
    client_write.flush().await.unwrap();

    let status_line = reader.next_line().await.unwrap().unwrap();
    let status_resp: Value = serde_json::from_str(&status_line).unwrap();
    assert_eq!(status_resp["id"], 4);
    let status_payload: Value =
        serde_json::from_str(status_resp["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(status_payload["authenticated"], false);

    drop(client_write);
    handle.await.unwrap().unwrap();
}

/// Tests `.session` (FileSessionStore), `session_label`, and `save_session` via MCP tools.
#[tokio::test]
async fn it_mcp_session_store_and_configure_ok() {
    use gelbooru_api_rs::FileSessionStore;

    let (base_url, recorded) = spawn_mock_api().await;
    let temp_dir =
        std::env::temp_dir().join(format!("gelbooru_mcp_session_it_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();
    let session_path = temp_dir.join("mock_booru.session");

    // 1. Attempting save_session without an attached SessionStore returns an error
    let no_store_server = mock_client(&base_url).mcp();
    let no_store_status = unwrap_ok_json(
        no_store_server.call_tool("client_status", json!({})).await,
        "client_status(no_store)",
    );
    assert_eq!(no_store_status["session_store_configured"], false);
    assert_eq!(no_store_status["session_exists"], false);

    let err_save = no_store_server
        .call_tool(
            "client_configure",
            json!({
                "api_key": "k1",
                "user_id": "u1",
                "save_session": true
            }),
        )
        .await;
    assert_eq!(err_save.is_error, Some(true));
    assert!(
        err_save.content[0]
            .as_text()
            .unwrap()
            .text
            .contains("SessionStore")
    );

    // 2. With FileSessionStore attached: configure, label, and persist to disk
    let client = GelbooruClient::builder()
        .with_base_url(&base_url)
        .with_session_file(&session_path)
        .clear_limits()
        .with_max_retries(0)
        .build();
    let server = client.mcp();

    let saved_status = unwrap_ok_json(
        server
            .call_tool(
                "client_configure",
                json!({
                    "api_key": "persisted_secret_key",
                    "user_id": "555777",
                    "session_label": "mock-booru",
                    "save_session": true
                }),
            )
            .await,
        "client_configure(save_session)",
    );
    assert_eq!(saved_status["authenticated"], true);
    assert_eq!(saved_status["session_store_configured"], true);
    assert_eq!(saved_status["session_exists"], true);
    assert_eq!(saved_status["session_label"], "mock-booru");
    assert!(session_path.exists());

    // 3. Restore a new client from the saved .session file and verify credential injection
    let restored_client = GelbooruClient::builder()
        .with_base_url(&base_url)
        .with_session_store(FileSessionStore::new(&session_path))
        .clear_limits()
        .with_max_retries(0)
        .build();
    restored_client.session().load().await.unwrap().unwrap();
    let restored_server = restored_client.mcp();

    unwrap_ok_json(
        restored_server
            .call_tool("posts_get", json!({ "id": 12_582_330 }))
            .await,
        "posts_get(restored_session)",
    );
    {
        let reqs = recorded.lock().unwrap();
        let last_post_req = reqs
            .iter()
            .rev()
            .find(|r| r.target.contains("s=post"))
            .unwrap();
        let qp = parse_query_params(&last_post_req.target);
        assert_eq!(
            qp.get("api_key").map(String::as_str),
            Some("persisted_secret_key")
        );
        assert_eq!(qp.get("user_id").map(String::as_str), Some("555777"));
    }

    // 4. Clearing auth with save_session=true deletes the file from disk
    let cleared = unwrap_ok_json(
        restored_server
            .call_tool(
                "client_configure",
                json!({ "clear_auth": true, "save_session": true }),
            )
            .await,
        "client_configure(clear_and_save)",
    );
    assert_eq!(cleared["authenticated"], false);
    assert_eq!(cleared["session_exists"], false);
    assert!(cleared["session_label"].is_null());
    assert!(!session_path.exists());

    let _ = std::fs::remove_dir_all(&temp_dir);
}
