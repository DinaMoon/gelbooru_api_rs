use dotenvy::dotenv;
use gelbooru_api_rs::{GelbooruClient, Result};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> Result<()> {
    // Optional: load variables from a local `.env` file into the process environment.
    // The library itself only reads process env vars, so binaries decide whether to load `.env`.
    // In production (Docker/systemd/CI), omit this if variables are already set in the environment.
    dotenv().ok();

    // Optional: initialize `env_logger` so outgoing requests and library warnings are printed.
    // Respects `RUST_LOG` and falls back to `Info` level when unset.
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();

    // Create an authenticated client from environment variables (.env or process env)
    let client = GelbooruClient::from_env()?;

    let target_post = 14522914; // Replace with the ID of the post you want to fetch

    println!("\n--- 🎯 Fetching a single post by ID ---");
    if let Ok(post) = client.api().posts().get_by_id(target_post).await {
        println!(
            "Post {} loaded. Owner: {}",
            target_post,
            post.owner.as_deref().unwrap_or("Unknown")
        );
    }

    Ok(())
}
