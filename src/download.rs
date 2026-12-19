//! Streaming asynchronous media download module for Gelbooru ([`Downloader`][crate::download::Downloader], [`DownloadResult`][crate::download::DownloadResult], [`DownloadProgress`][crate::download::DownloadProgress]).
//!
//! 💾 **Available only when the `download` feature is enabled!**
//!
//! Provides reliable downloading of original images, GIFs, and videos from the Gelbooru CDN:
//! - Automatically sets the `Referer: https://gelbooru.com/` header to bypass anti-hotlink placeholders;
//! - Validates `Content-Type` and first-chunk magic bytes (`<!`, `<html`, `<?xml`) to reject CDN HTML errors;
//! - Performs atomic writes via a temporary `.bak` file followed by renaming to `{md5}.{ext}`;
//! - Skips re-downloading when the file already exists in the local cache (`is_new = false`).
//!
//! ### Quick Start
//!
//! ```rust,no_run
//! use gelbooru_api_rs::GelbooruClient;
//! use gelbooru_api_rs::download::DownloadProgress;
//! use std::path::Path;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let client = GelbooruClient::default();
//! let post = client.api().posts().get_by_id(12582330).await?;
//!
//! let res = client.downloader().download_post(&post, Path::new("./downloads"), Some(|ev| {
//!     if let DownloadProgress::Started { total_size } = ev {
//!         println!("Download started ({:?} bytes)", total_size);
//!     }
//! })).await?;
//! println!("Saved to: {:?}", res.path);
//! # Ok(())
//! # }
//! ```

use crate::client::GelbooruClient;
use crate::error::{GelbooruError, Result};
use crate::models::post::Post;
use crate::reqwest;
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio::io::AsyncWriteExt;

/// Detailed result of a file download operation.
///
/// 💾 **Available only when the `download` feature is enabled!**
#[derive(Debug, Clone)]
pub struct DownloadResult {
    /// Final absolute or relative path to the file on disk ([`PathBuf`]).
    pub path: PathBuf,
    /// Whether the file was downloaded from the network (`true`) or already existed locally (`false`) ([bool]).
    pub is_new: bool,
    /// Final file size in bytes ([u64]).
    pub size: u64,
}

/// Progress events emitted during asynchronous media downloads.
///
/// 💾 **Available only when the `download` feature is enabled!**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadProgress {
    /// Download started. Reports the total file size in bytes if the server returned `Content-Length`.
    Started {
        /// Total size of the file being downloaded in bytes, if known ([Option]\<[u64]\>).
        total_size: Option<u64>,
    },
    /// Another chunk of data was received, reporting its byte delta.
    Transferred {
        /// Number of bytes received in the current chunk ([u64]).
        delta: u64,
    },
}

/// Helper for efficient asynchronous downloading of Gelbooru post media files.
///
/// 💾 **Available only when the `download` feature is enabled!**
#[derive(Clone)]
pub struct Downloader {
    /// Gelbooru client adapter with preconfigured rate limiter and timeouts.
    client: GelbooruClient,
}

impl Downloader {
    /// Internal constructor for the download module.
    pub(crate) fn new(client: GelbooruClient) -> Self {
        Self { client }
    }

    /// Asynchronously downloads a post's original media file into the target directory.
    ///
    /// Integrated with the [`MoonClient`][moonclient::MoonClient] transport core:
    /// - Automatically awaits `RateLimiter` permits before issuing the request;
    /// - Uses timeouts configured on [`GelbooruClient`];
    /// - Writes atomically through temporary `.bak` files.
    ///
    /// # Arguments
    ///
    /// * `post` — [`Post`] object containing metadata and the file URL.
    /// * `dir` — Target destination directory ([`&Path`][Path]).
    /// * `progress_callback` — Optional callback for tracking download progress ([`DownloadProgress`]).
    ///
    /// # Returns
    ///
    /// A [`DownloadResult`] with the file path, `is_new` flag, and size in bytes.
    ///
    /// # Errors
    ///
    /// Returns [`GelbooruError`] on file creation errors, network failures, or HTML error pages from the CDN.
    pub async fn download_post<F>(
        &self,
        post: &Post,
        dir: &Path,
        progress_callback: Option<F>,
    ) -> Result<DownloadResult>
    where
        F: Fn(DownloadProgress) + Send + Sync + 'static,
    {
        if !dir.exists() {
            fs::create_dir_all(dir).await?;
        }

        let file_url = &post.file_url;
        let ext = file_url.split('.').next_back().unwrap_or("jpg");
        let final_filename = format!("{}.{}", post.hash, ext);
        let final_path = dir.join(&final_filename);

        // Check local cache
        if final_path.exists() {
            let metadata = fs::metadata(&final_path).await?;
            return Ok(DownloadResult {
                path: final_path,
                is_new: false,
                size: metadata.len(),
            });
        }

        let temp_filename = format!("{}.bak", post.hash);
        let temp_path = dir.join(&temp_filename);

        // Attach Referer header to bypass Gelbooru CDN anti-hotlink protection
        let request = self
            .client
            .http
            .get(file_url)
            .header(reqwest::header::REFERER, "https://gelbooru.com/");

        // Execute the network request through MoonClient
        let response = self.client.execute::<reqwest::Response>(request).await?;

        // Inspect Content-Type in case the server returned an HTML/XML error instead of an image
        if let Some(ct) = response.headers().get(reqwest::header::CONTENT_TYPE)
            && let Ok(ct_str) = ct.to_str()
            && (ct_str.contains("text/html")
                || ct_str.contains("text/xml")
                || ct_str.contains("application/xml"))
        {
            return Err(GelbooruError::ApiError {
                status: response.status().as_u16(),
                message: "GELBOORU_CDN_RETURNED_HTML".to_string(),
            });
        }

        let total_size = response.content_length();

        if let Some(ref cb) = progress_callback {
            cb(DownloadProgress::Started { total_size });
        }

        let mut file = fs::File::create(&temp_path).await?;
        let mut stream = response.bytes_stream();

        let mut downloaded_bytes = 0;
        let mut first_chunk = true;

        while let Some(chunk_result) = stream.next().await {
            let chunk = match chunk_result {
                Ok(c) => c,
                Err(e) => {
                    // Remove partial file on network failure
                    let _ = fs::remove_file(&temp_path).await;
                    return Err(GelbooruError::Network(e.to_string()));
                }
            };

            // Validate first-chunk magic bytes to ensure this is not an HTML placeholder (<! / <html)
            if first_chunk {
                first_chunk = false;
                if chunk.starts_with(b"<!")
                    || chunk.starts_with(b"<html")
                    || chunk.starts_with(b"<?xml")
                {
                    let _ = fs::remove_file(&temp_path).await;
                    return Err(GelbooruError::ApiError {
                        status: 200,
                        message: "GELBOORU_CDN_RETURNED_HTML".to_string(),
                    });
                }
            }

            let len = chunk.len() as u64;
            if let Err(e) = file.write_all(&chunk).await {
                let _ = fs::remove_file(&temp_path).await;
                return Err(GelbooruError::Io(e));
            }
            downloaded_bytes += len;

            if let Some(ref cb) = progress_callback {
                cb(DownloadProgress::Transferred { delta: len });
            }
        }

        file.flush().await?;

        // Rename temporary .bak file to its final path
        fs::rename(&temp_path, &final_path).await?;

        Ok(DownloadResult {
            path: final_path,
            is_new: true,
            size: downloaded_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::DownloadProgress;
    use crate::test_common;
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    };

    /// Live test for streaming a post's original media file and verifying local cache reuse.
    ///
    /// **API Endpoint:** `GET /index.php?page=dapi&s=post&q=index&id=12582330` + CDN Download
    #[tokio::test]
    #[ignore = "Requires active network connection"]
    async fn fetch_download_post_ok() {
        let client = test_common::setup_client(true).await;
        let post = client
            .api()
            .posts()
            .get_by_id(12_582_330)
            .await
            .expect(&crate::tr!("gelbooru-expect-fetch-reference-post"));

        let temp_dir = std::env::temp_dir().join("gelbooru_api_fetch_download_test");
        let _ = tokio::fs::remove_dir_all(&temp_dir).await;

        let transferred = Arc::new(AtomicU64::new(0));
        let transferred_cb = Arc::clone(&transferred);

        let first = client
            .downloader()
            .download_post(
                &post,
                &temp_dir,
                Some(move |progress| {
                    if let DownloadProgress::Transferred { delta } = progress {
                        transferred_cb.fetch_add(delta, Ordering::Relaxed);
                    }
                }),
            )
            .await
            .expect(&crate::tr!("gelbooru-expect-download-post-media"));

        assert!(first.is_new, "First download must return is_new=true");
        assert!(first.size > 0, "File size must be positive");
        assert_eq!(transferred.load(Ordering::Relaxed), first.size);

        let second = client
            .downloader()
            .download_post::<fn(DownloadProgress)>(&post, &temp_dir, None)
            .await
            .expect(&crate::tr!("gelbooru-expect-verify-download-cache"));

        assert!(
            !second.is_new,
            "Second call for the same post must return is_new=false from cache"
        );
        assert_eq!(second.size, first.size);

        let _ = tokio::fs::remove_dir_all(&temp_dir).await;
    }
}
