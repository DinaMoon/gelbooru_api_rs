use dotenvy::dotenv;
use gelbooru_api_rs::api::enums::Rating;
use gelbooru_api_rs::api::filters::PostFilters;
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

    println!("--- 🔍 Searching posts by tags ---");

    let filters = PostFilters::new()
        .with_tags(&["1girl", "smile"])
        .with_limit(5);

    let response = client.api().posts().get_list(filters).await?;

    println!("Total found: {}", response.attributes.count);
    for post in response.data {
        match post.rating {
            Rating::Explicit => println!("🔞 Warning: Explicit 18+ content!"),
            Rating::Sensitive => println!("⚠️ Sensitive content"),
            _ => println!("✅ General content"),
        }
        println!("ID: {} | URL: {}", post.id, post.file_url);
        println!(
            "Tags (first 5): {:?}",
            post.tags.iter().take(5).collect::<Vec<_>>()
        );
        println!("---");
    }

    Ok(())
}
