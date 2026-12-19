use dotenvy::dotenv;
use gelbooru_api_rs::api::enums::Rating;
use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};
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

    // Find posts with ID greater than or equal to 10 million
    let id_filter = SearchTag::id(Comparison::GreaterOrEqual, 10_000_000);

    // Search for 5 posts tagged with "1girl" and "smile"
    let filters = PostFilters::new()
        .with_tags(&["1girl", "smile"])
        .with_filter(id_filter)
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

    println!("\n--- 📝 Tag autocomplete ---");
    let suggestions = client.api().tags().autocomplete("sky", 5).await?;
    for s in suggestions {
        println!("Tag: {} (Posts: {})", s.value, s.post_count);
    }

    println!("\n--- 🎯 Fetching a single post by ID ---");
    if let Ok(post) = client.api().posts().get_by_id(10034).await {
        println!(
            "Post 10034 loaded. Owner: {}",
            post.owner.as_deref().unwrap_or("Unknown")
        );
    }

    Ok(())
}
