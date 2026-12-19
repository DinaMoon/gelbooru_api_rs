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

    println!("\n--- 📝 Tag autocomplete ---");
    let suggestions = client.api().tags().autocomplete("1girl", 5).await?;
    for s in suggestions {
        println!("Tag: {} (Posts: {})", s.value, s.post_count);
    }

    Ok(())
}
