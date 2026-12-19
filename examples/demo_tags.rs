use dotenvy::dotenv;
use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
use gelbooru_api_rs::api::filters::TagFilters;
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

    println!("--- 🏷️ Tags API demo ---");

    // 1. Pattern search
    println!("\n🔍 1. Searching popular tags starting with 'rust'...");
    let filters = TagFilters::new()
        .with_name_pattern("rust%")
        .with_sorting(TagSortField::Count)
        .with_order(SortOrder::Desc)
        .with_limit(5);

    let response = client.api().tags().get_list(filters).await?;

    for tag in &response.data {
        println!(
            "ID: {:<8} | {:<20} | Posts: {}",
            tag.id, tag.name, tag.count
        );
    }

    // 2. Lookup specific tags by name
    println!("\n🔍 2. Looking up specific tags: 'elf' and 'computer'...");
    let multi_filters = TagFilters::new().with_names(&["elf", "computer"]);

    let response_multi = client.api().tags().get_list(multi_filters).await?;
    for tag in &response_multi.data {
        println!("✅ Found: {} (type: {})", tag.name, tag.tag_type);
    }

    // 3. Pagination via after_id
    if let Some(last_tag) = response.data.last() {
        let start_id = last_tag.id; // Use the ID of a real tag from the first query
        println!(
            "\n🔍 3. Pagination: tags after ID {} (sorted by Date Asc)...",
            start_id
        );

        let page_filters = TagFilters::new()
            .with_after_id(start_id)
            .with_sorting(TagSortField::Date)
            .with_order(SortOrder::Asc)
            .with_limit(3);

        let response_page = client.api().tags().get_list(page_filters).await?;
        for tag in &response_page.data {
            println!("ID: {} -> {}", tag.id, tag.name);
        }
    } else {
        println!("\n⚠️ First query returned no data, skipping step 3.");
    }

    Ok(())
}
