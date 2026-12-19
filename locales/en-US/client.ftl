# --- Offset Bypass & Cursor Pagination ---
gelbooru-offset-bypass-reactive-fallback = ⚠️ [Offset Bypass] Unexpected offset wall at pid={$pid}; reactively shrinking window to max_safe_pid={$max_safe_pid}
gelbooru-offset-bypass-incompatible-sort = ⚠️ Automatic ID-based offset bypass is incompatible with non-ID sorting (score/rating/random); falling back to a standard request.
gelbooru-offset-bypass-shrink-window = ⚠️ [Offset Bypass] Offset wall hit at window boundary; shrinking max_safe_pid to {$max_safe_pid}
gelbooru-offset-bypass-cursor-reset = 🧪 [Offset Bypass] Resetting offset via cursor id:{$direction}{$pivot} (pages remaining: {$remaining})
gelbooru-expect-boundary-non-empty = Internal invariant: non-empty boundary_resp was checked above.

# --- PostPaginator ---
gelbooru-paginator-window-reset = 🧪 [PostPaginator] Window limit reached ({$pages} pages), resetting via id:{$direction}{$pivot}
gelbooru-paginator-reactive-reset = 🧪 [PostPaginator] Reactive reset after Too deep via id:{$direction}{$pivot}

# --- Search Filters ---
gelbooru-filter-wildcard-unsupported = Wildcard operator '*' is not supported for this tag kind. Ignoring.
gelbooru-filter-random-seed-out-of-range = Random sort seed should be between 0 and 10000. Provided: {$seed}. Gelbooru may ignore it.

# --- Client, Auth & Session ---
gelbooru-session-saved-to-disk = 💾 Session successfully saved to disk: {$path}
gelbooru-session-deleted-from-disk = 🗑️ Session file deleted from disk: {$path}
gelbooru-session-load-failed = ⚠️ Failed to load session from '{$path}': {$error}
gelbooru-session-save-failed = ⚠️ Failed to save session: {$error}
gelbooru-session-base-url-mismatch = ⚠️ Loaded session base URL ({$session_url}) differs from client base URL ({$client_url}).
gelbooru-err-invalid-base-url = Invalid base URL '{$url}': {$error}
gelbooru-err-auth-required = Authorization required. Call client.session().load() or client.set_auth()
gelbooru-err-session-load-task = Failed to execute the background session load task
gelbooru-err-session-save-task = Failed to execute the background session save task
gelbooru-err-session-clear-task = Failed to execute the background session clear task
gelbooru-err-non-hierarchical-url = non-hierarchical URL
gelbooru-err-invalid-session-url = invalid URL in session file
gelbooru-err-env-missing-both = Missing required environment variables: GELBOORU_API_KEY and GELBOORU_USER_ID
gelbooru-err-env-missing-key = Missing required environment variable: {$var}

# --- Test Expectations ---
gelbooru-expect-build-url = Failed to build URL
gelbooru-expect-fetch-post-by-id = Failed to fetch post by ID
gelbooru-expect-fetch-post-list = Failed to fetch post list from server
gelbooru-expect-fetch-reference-post = Failed to fetch reference post 12582330
gelbooru-expect-download-post-media = Failed to download post media file
gelbooru-expect-verify-download-cache = Failed to verify local cache on second download
gelbooru-expect-fetch-tag-list = Failed to fetch tag list from server
gelbooru-expect-fetch-raw-tag-list = Failed to fetch raw JSON tag list
gelbooru-expect-serialize-tag-response = Failed to serialize GelbooruResponse<Tag>
gelbooru-expect-fetch-autocomplete = Failed to fetch autocomplete suggestions
gelbooru-expect-fetch-raw-autocomplete = Failed to fetch raw JSON autocomplete response
gelbooru-expect-serialize-autocomplete = Failed to serialize Vec<AutocompleteResult>
gelbooru-expect-fetch-raw-post-list = Failed to fetch raw JSON post list
gelbooru-expect-serialize-post-response = Failed to serialize GelbooruResponse<Post>
gelbooru-expect-fetch-raw-post = Failed to fetch raw JSON post
gelbooru-expect-serialize-post = Failed to serialize Post
gelbooru-expect-request-md5-filter = Request failed for md5 filter
gelbooru-expect-fetch-raw-md5 = Failed to fetch raw JSON for md5 filter
gelbooru-expect-serialize-md5-response = Failed to serialize md5 response
gelbooru-expect-request-rating-sort = Request failed for rating + sort:id:desc filter
gelbooru-expect-offset-wall-error = Expected Too deep offset wall error when bypass is disabled
gelbooru-expect-offset-bypass-success = Offset wall bypass via ID cursor should succeed
gelbooru-expect-load-page = Failed to load page {$page}
gelbooru-expect-page-non-empty = Page {$page} must not be empty
