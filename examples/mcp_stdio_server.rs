use dotenvy::dotenv;
use gelbooru_api_rs::GelbooruMcpServer;
use std::env;

/// Standalone Gelbooru MCP server over `stdin` / `stdout`.
///
/// Reads optional environment variables:
/// - `GELBOORU_API_ENDPOINT` (or `API_GELBOORU`) — custom API URL (mirror or proxy);
/// - `GELBOORU_SESSION_FILE` — path to a saved session file (`gelbooru.session`);
/// - `GELBOORU_API_KEY` and `GELBOORU_USER_ID` — API authentication credentials;
/// - `GELBOORU_MCP_DOWNLOAD_DIR` — allowed directory for saving downloaded media files.
///
/// Important: when running over `stdio`, `stdout` is reserved exclusively for JSON-RPC
/// framing, so `env_logger` diagnostic output is written strictly to `stderr`.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Optional: load variables from a local `.env` file into the process environment.
    // The library itself only reads process env vars, so binaries decide whether to load `.env`.
    dotenv().ok();

    // Initialize `env_logger` (writes to `stderr`, keeping `stdout` clean for JSON-RPC framing).
    // Control verbosity via the `RUST_LOG` environment variable.
    env_logger::init();

    let base_server = GelbooruMcpServer::from_env();
    let mut mcp_builder = base_server
        .client()
        .clone()
        .mcp_builder()
        .with_server_info("gelbooru-mcp", env!("CARGO_PKG_VERSION"));

    if let Ok(download_dir) = env::var("GELBOORU_MCP_DOWNLOAD_DIR") {
        let trimmed = download_dir.trim();
        if !trimmed.is_empty() {
            mcp_builder = mcp_builder.with_allowed_dir(trimmed);
        }
    }

    let server = mcp_builder.build();
    log::info!(
        "Starting Gelbooru MCP server (tools: {})",
        server.tool_definitions().len()
    );

    server.serve_stdio().await?;
    Ok(())
}
