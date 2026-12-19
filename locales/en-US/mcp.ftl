# --- MCP Server & Transport ---
gelbooru-mcp-instructions = Gelbooru API MCP server. Use `posts_search` to search posts by tags, exclusions, score/width/height/id ranges, rating, and sorting; `tags_search` and `tags_autocomplete` to look up exact tag names; `posts_get` to retrieve full post details. Configure `api_key` and `user_id` via `client_configure` or environment variables if needed.
gelbooru-mcp-tool-not-found-config = MCP tool '{$name}' was not found or is disabled by configuration.
gelbooru-mcp-tool-not-found = MCP tool '{$name}' was not found or is disabled.
gelbooru-mcp-stdio-start-error = Failed to start stdio MCP server: {$error}
gelbooru-mcp-io-start-error = Failed to start IO MCP server: {$error}
gelbooru-mcp-task-error = MCP server task failed: {$error}
gelbooru-mcp-dispatch-call = MCP tools/call: {$exposed} (raw={$raw})

# --- MCP Common Errors & Security Policies ---
gelbooru-mcp-invalid-args = Invalid MCP tool arguments: {$error}
gelbooru-mcp-invalid-format = Unknown output format format='{$format}'. Allowed: 'json' or 'xml'.
gelbooru-mcp-required-param = Required parameter '{$field}' is missing or empty.
gelbooru-mcp-mutations-denied = Operation '{$operation}' is denied by MCP security policy (`allow_mutations = false`).
gelbooru-mcp-file-io-denied = File operation '{$operation}' is denied by MCP security policy (`allow_file_io = false`).
gelbooru-mcp-path-empty = Path for operation '{$operation}' cannot be empty.
gelbooru-mcp-path-parent-dir = Path '{$path}' for operation '{$operation}' contains disallowed parent directory traversal '..'.
gelbooru-mcp-allowed-dir-unavailable = Allowed directory '{$dir}' is unavailable: {$error}
gelbooru-mcp-invalid-root-path = Disallowed root path '{$path}' for operation '{$operation}'.
gelbooru-mcp-path-outside-allowed-dir = Path '{$path}' for operation '{$operation}' escapes the allowed directory '{$dir}'.
gelbooru-mcp-resolve-base-dir-failed = Failed to determine an existing base directory for path '{$path}'.
gelbooru-mcp-resolve-parent-dir-failed = Failed to determine parent directory for path '{$path}'.
gelbooru-mcp-canonicalize-path-failed = Failed to canonicalize path '{$path}': {$error}

# --- MCP Tool Validation Errors ---
gelbooru-mcp-limit-positive = Parameter 'limit' must be greater than 0.
gelbooru-mcp-sort-order-requires-field = Parameter 'sort_order' cannot be passed without 'sort_field'.
gelbooru-mcp-cursor-comparison-requires-id = Parameter 'cursor_comparison' requires 'cursor_id'.
gelbooru-mcp-score-requires-number = Filter 'score' requires field 'number'.
gelbooru-mcp-score-out-of-range = Value score={$value} is out of i32 range.
gelbooru-mcp-unknown-filter-kind = Unknown filter kind='{$kind}'.
gelbooru-mcp-unknown-comparison = Unknown comparison operator '{$op}'. Allowed: >, >=, <, <=, =.
gelbooru-mcp-filter-requires-number = Filter '{$field}' requires numeric field 'number'.
gelbooru-mcp-value-negative = Value '{$field}'={$value} cannot be negative.
gelbooru-mcp-value-u32-out-of-range = Value '{$field}'={$value} is out of unsigned 32-bit integer range.
gelbooru-mcp-rating-empty = Content rating cannot be empty.
gelbooru-mcp-invalid-rating = Invalid rating '{$rating}': {$error}
gelbooru-mcp-unknown-sort-field = Unknown sort field '{$field}'. Allowed: {$variants}.
gelbooru-mcp-unknown-sort-order = Unknown sort order '{$order}'. Allowed: {$variants}.
gelbooru-mcp-max-pages-range = Parameter 'max_pages' must be in range 1..={$max}.
gelbooru-mcp-unknown-tag-sort-field = Unknown tag sort field '{$field}'. Allowed: {$variants}.
gelbooru-mcp-download-size-exceeded = File size ({$size} bytes) exceeds MCP `max_download_bytes` limit ({$limit} bytes). Use 'save_file' / 'save_post' or choose variant='sample'/'preview'.
gelbooru-mcp-save-post-dir-required = Parameter 'dir' (or configured `allowed_dir`) is required for action='save_post'.
gelbooru-mcp-unknown-download-action = Unknown action='{$action}' for posts_download
gelbooru-mcp-unknown-media-variant = Unknown media variant '{$variant}'. Allowed: 'original', 'sample', 'preview'.
gelbooru-mcp-auth-both-required = Both 'api_key' and 'user_id' parameters are required to configure Gelbooru authentication.
gelbooru-mcp-session-store-not-configured = Session store is not configured. Set `GELBOORU_SESSION_FILE` or attach a `FileSessionStore` on the client.

# --- MCP Common Schemas ---
gelbooru-mcp-schema-output-format = Response output format: json (default) or xml (via GelbooruResponse::to_xml)

# --- MCP Tools: Posts ---
gelbooru-mcp-tool-posts-search-title = Search Gelbooru Posts
gelbooru-mcp-tool-posts-search-desc = Searches posts via /index.php?page=dapi&s=post&q=index with full support for tags, exclusions, ratings, id/score/width/height comparisons, sorting (including sort:random), pagination, and JSON or XML export.
gelbooru-mcp-tool-posts-get-title = Get Gelbooru Post by ID
gelbooru-mcp-tool-posts-get-desc = Fetches the full details of a specific Gelbooru post by its numeric ID (in JSON or XML format).
gelbooru-mcp-schema-posts-get-id = Numeric Gelbooru post ID
gelbooru-mcp-schema-post-tags = List of search tags (e.g. ["1girl", "smile"])
gelbooru-mcp-schema-post-exclude-tags = List of excluded tags (adds '-' prefix)
gelbooru-mcp-schema-post-rating = Post content rating (`rating:<value>`)
gelbooru-mcp-schema-post-exclude-rating = Exclude specified content rating (`-rating:<value>`)
gelbooru-mcp-schema-post-md5 = Search by file MD5 hash (`md5:<hash>`)
gelbooru-mcp-schema-post-owner = Uploader username (`user:<owner>`)
gelbooru-mcp-schema-post-source = Filter by source (`source:<value>`)
gelbooru-mcp-schema-post-sort-field = Sort field (`sort:<field>:<order>`)
gelbooru-mcp-schema-post-sort-order = Sort direction (defaults to `desc` when `sort_field` is specified)
gelbooru-mcp-schema-post-sort-random = Enable random sorting (`sort:random`)
gelbooru-mcp-schema-post-sort-random-seed = Seed for deterministic random sorting (`sort:random:<seed>`, typically 0..=10000)
gelbooru-mcp-schema-post-filters = Arbitrary list of typed SearchTag filters (including id/score/width/height comparisons, negated, and wildcard)
gelbooru-mcp-schema-post-filter-kind = Kind of SearchTag filter
gelbooru-mcp-schema-post-filter-value = String value for general/exclude/md5/rating/owner/source
gelbooru-mcp-schema-post-filter-comparison = Comparison operator for id/score/width/height
gelbooru-mcp-schema-post-filter-number = Numeric value for id/score/width/height
gelbooru-mcp-schema-post-filter-sort-field = Sort field for kind='sort'
gelbooru-mcp-schema-post-filter-sort-order = Sort order for kind='sort'
gelbooru-mcp-schema-post-filter-seed = Optional seed for kind='sort_random'
gelbooru-mcp-schema-post-filter-negated = Add '-' exclusion prefix
gelbooru-mcp-schema-post-filter-wildcard = Add '*' wildcard suffix (for general, md5, owner, source)
gelbooru-mcp-schema-post-id = Exact post `id` query parameter
gelbooru-mcp-schema-post-limit = Number of posts per page (1..=100)
gelbooru-mcp-schema-post-page = Pagination page number (`pid`, 0-based)
gelbooru-mcp-schema-post-cursor-comparison = ID cursor operator (`id:<`, `id:<=`, `id:>`, `id:>=`, `id:`), resets `pid` to 0
gelbooru-mcp-schema-post-cursor-id = Pivot post ID for cursor (`experimental`, usually paired with cursor_comparison; defaults to '<')

# --- MCP Tools: Paginate ---
gelbooru-mcp-tool-posts-paginate-title = Cursor-based Post Pagination
gelbooru-mcp-tool-posts-paginate-desc = Sequentially fetches up to `max_pages` pages of posts via `PostPaginator` with automatic ID-cursor offset wall (`Too deep`) bypass.
gelbooru-mcp-schema-paginate-max-pages = Maximum number of pages to fetch sequentially via PostPaginator (default 2, max 20)

# --- MCP Tools: Tags ---
gelbooru-mcp-tool-tags-search-title = Search Tag Metadata
gelbooru-mcp-tool-tags-search-desc = Searches tags via /index.php?page=dapi&s=tag&q=index by exact name, name list, SQL LIKE pattern (`name_pattern`, e.g. `rust%`), ID, `after_id`, and sorting.
gelbooru-mcp-schema-tag-limit = Maximum number of tags
gelbooru-mcp-schema-tag-id = Specific numeric tag ID
gelbooru-mcp-schema-tag-after-id = Return tags with ID strictly greater than specified
gelbooru-mcp-schema-tag-name = Search by exact single tag name
gelbooru-mcp-schema-tag-names = Search by multiple exact tag names
gelbooru-mcp-schema-tag-name-pattern = Search by SQL LIKE pattern (`_` for one character, `%` for any substring)
gelbooru-mcp-schema-tag-order = Sort direction (`asc` or `desc`)
gelbooru-mcp-schema-tag-orderby = Tag sort field (`date`, `count`, `name`)
gelbooru-mcp-tool-tags-autocomplete-title = Tag Autocomplete
gelbooru-mcp-tool-tags-autocomplete-desc = Fast tag prefix suggestion lookup via /index.php?page=autocomplete2.
gelbooru-mcp-schema-tag-autocomplete-term = Tag name prefix to search suggestions for (required)
gelbooru-mcp-schema-tag-autocomplete-limit = Maximum number of suggestions (default 10)

# --- MCP Tools: Media ---
gelbooru-mcp-tool-posts-download-title = Download Post Media
gelbooru-mcp-tool-posts-download-desc-with-download = Downloads a Gelbooru post media file by ID: returns base64 contents (`download_base64`), saves the chosen variant to a file path (`save_file`, requires allow_file_io), or saves the original via `Downloader` as `{"{md5}.{ext}"}` with caching in a directory (`save_post`, requires allow_file_io and `download` feature).
gelbooru-mcp-tool-posts-download-desc-no-download = Downloads a Gelbooru post media file by ID: returns base64 contents (`download_base64`) or saves the chosen variant to a file path (`save_file`, requires allow_file_io).
gelbooru-mcp-schema-media-action = Media download mode
gelbooru-mcp-schema-media-post-id = Numeric Gelbooru post ID
gelbooru-mcp-schema-media-variant = Image variant for download_base64 and save_file (default original)
gelbooru-mcp-schema-media-path = Target disk file path (required for action='save_file')
gelbooru-mcp-schema-media-dir = Target directory for action='save_post' (defaults to '.' inside allowed_dir if set)

# --- MCP Tools: Client ---
gelbooru-mcp-tool-client-status-title = Gelbooru Client Status
gelbooru-mcp-tool-client-status-desc = Returns the current base URL, authentication status (with api_key masked by default), response buffer limit, enabled build features, and MCP security policies.
gelbooru-mcp-tool-client-configure-title = Configure Gelbooru Client
gelbooru-mcp-tool-client-configure-desc = Modifies parameters of the running GelbooruClient: credentials (`api_key`/`user_id` or `clear_auth`), RPS/RPM or `limits`, timeouts, `max_response_size`, and offset wall bypass settings (`experimental`). Requires `allow_mutations = true`.
gelbooru-mcp-schema-client-api-key = Gelbooru user API key (must be paired with user_id)
gelbooru-mcp-schema-client-user-id = Gelbooru user ID (must be paired with api_key)
gelbooru-mcp-schema-client-clear-auth = Clear stored authentication credentials
gelbooru-mcp-schema-client-rps = Requests per second limit (RPS)
gelbooru-mcp-schema-client-rpm = Requests per minute limit (RPM)
gelbooru-mcp-schema-client-limits = Replace all rate limiting rules with an array of {"{ requests, window_secs }"}
gelbooru-mcp-schema-client-timeout-secs = HTTP request timeout in seconds
gelbooru-mcp-schema-client-infinite-timeout = If true, disables request timeouts
gelbooru-mcp-schema-client-max-response-size = Maximum response body size in bytes
gelbooru-mcp-schema-client-offset-bypass = Enable or disable automatic ID-cursor offset wall bypass
gelbooru-mcp-schema-client-offset-limit = Offset threshold (`pid * limit`) to trigger ID-based offset reset
gelbooru-mcp-schema-client-session-label = Optional session profile label (e.g., "gelbooru" or "rule34")
gelbooru-mcp-schema-client-save-session = Persist the current (or cleared) session to the configured SessionStore (e.g. a .session file)
