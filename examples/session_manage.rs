// =============================================================================
// 🔐 Gelbooru API — Managing .session files for multiple Booru instances
// =============================================================================
//
// This example demonstrates:
// 1. Saving separate session profiles (`gelbooru.session` and `rule34.session`)
//    via `FileSessionStore` bound to different `base_url` and `label` values.
// 2. Quickly initializing a client from disk via `GelbooruClient::from_session_file`.
// 3. Verifying authorization (`ensure_authorized`), rotating keys, and clearing session files.
//
// Run:
//   cargo run --example session_manage

use gelbooru_api_rs::{FileSessionStore, GelbooruClient, Result, Session};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> Result<()> {
    let temp_dir = std::env::temp_dir().join(format!("gelbooru_session_demo_{}", std::process::id()));
    let gelbooru_path = temp_dir.join("gelbooru.session");
    let rule34_path = temp_dir.join("rule34.session");

    // 1. Create a client for Gelbooru, attach FileSessionStore, and save the session
    let gelbooru_client = GelbooruClient::builder()
        .with_base_url("https://gelbooru.com")
        .with_session_file(&gelbooru_path)
        .build();

    let gelbooru_session = Session::new("demo_gelbooru_api_key_12345", "10001")
        .with_base_url("https://gelbooru.com/")
        .with_label("gelbooru-main");
    gelbooru_client
        .set_session(Some(gelbooru_session), true)
        .await;

    // 2. Create a separate session for Rule34 (same API surface, different keys and URL)
    let rule34_client = GelbooruClient::builder()
        .with_base_url("https://api.rule34.xxx")
        .with_session_store(FileSessionStore::new(&rule34_path))
        .build();

    let rule34_session = Session::new("demo_rule34_api_key_98765", "20002")
        .with_base_url("https://api.rule34.xxx/")
        .with_label("rule34-alt");
    rule34_client.set_session(Some(rule34_session), true).await;

    // 3. Restore clients directly from .session files
    let restored_gb = GelbooruClient::from_session_file(&gelbooru_path).await?;
    restored_gb.ensure_authorized()?;
    let gb_info = restored_gb.get_session().expect("Session must be loaded");
    println!(
        "Loaded profile {:?}: URL={}, user_id={}, api_key={}",
        gb_info.label,
        restored_gb.base_url(),
        gb_info.user_id,
        gb_info.masked_api_key()
    );

    let restored_r34 = GelbooruClient::from_session_file(&rule34_path).await?;
    restored_r34.ensure_authorized()?;
    let r34_info = restored_r34.get_session().expect("Session must be loaded");
    println!(
        "Loaded profile {:?}: URL={}, user_id={}, api_key={}",
        r34_info.label,
        restored_r34.base_url(),
        r34_info.user_id,
        r34_info.masked_api_key()
    );

    // 4. Clean up demo session files
    restored_gb.session().clear().await?;
    restored_r34.session().clear().await?;
    let _ = std::fs::remove_dir_all(&temp_dir);

    Ok(())
}
