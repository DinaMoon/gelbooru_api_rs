use dotenvy::dotenv;
use gelbooru_api_rs::api::enums::{Rating, SortField, SortOrder};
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

    let api_key = std::env::var("GELBOORU_API_KEY").unwrap_or_default();
    let user_id = std::env::var("GELBOORU_USER_ID").unwrap_or_default();

    let client = GelbooruClient::builder()
        .with_auth(api_key, user_id)
        .build();

    println!("🚀 Starting advanced filters demo...");

    // --- STEP 1: Filter by ID (ideal for harvesters) ---
    println!("\n[Step 1] Filtering by ID:");

    let harvester_filters = vec![SearchTag::id(Comparison::GreaterOrEqual, 12500000)];

    let filters_1 = PostFilters::new()
        .with_tags(&["1girl"])
        .with_filters(harvester_filters)
        .with_limit(2);

    print_results(&client, filters_1).await?;

    // --- STEP 2: Filter by dimensions and rating ---
    println!("\n[Step 2] Searching safe HD artwork:");

    let filters_2 = PostFilters::new()
        .with_filter(SearchTag::rating(Rating::General))
        .with_filter(SearchTag::width(Comparison::GreaterOrEqual, 1200))
        .with_filter(SearchTag::score(Comparison::Greater, 10))
        .with_limit(2);

    print_results(&client, filters_2).await?;

    // --- STEP 3: Combined search and sorting ---
    println!("\n[Step 3] Combined search sorted by score:");

    let filters_3 = PostFilters::new()
        .with_tags(&["landscape", "clouds"])
        .with_filter(SearchTag::exclude("blue_sky"))
        .with_filter(SearchTag::sort(SortField::Score, SortOrder::Desc))
        .with_limit(2);

    print_results(&client, filters_3).await?;

    println!("\n✨ Demo completed successfully!");
    Ok(())
}

/// Helper for pretty-printing search results.
async fn print_results(client: &GelbooruClient, filters: PostFilters) -> Result<()> {
    // Print the compiled tags query string for clarity
    if let Some(ref q) = filters.tags_query {
        println!("📝 Tags query: \"{}\"", q);
    }

    let response = client.api().posts().get_list(filters).await?;
    println!("📊 Found in database: {}", response.attributes.count);

    for post in response.data {
        let r_icon = match post.rating {
            Rating::Explicit => "🔞",
            Rating::Sensitive => "⚠️",
            _ => "✅",
        };
        println!(
            "{} [ID: {}] [{}x{}] Score: {} | URL: {}",
            r_icon, post.id, post.width, post.height, post.score, post.file_url
        );
    }
    Ok(())
}
