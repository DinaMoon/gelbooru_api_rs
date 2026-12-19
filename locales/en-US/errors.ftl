# Core generic keys (err-middleware, err-network, err-parse, err-io, err-config, err-unauthorized)
# are provided by the built-in moonclient dictionary.

# --- Gelbooru Specific Errors ---
err-xml-parse = XML parse error: {$error}
err-xml-serialize = XML serialization error: {$error}
err-xml-error = XML error: {$error}
err-gelbooru-api-error = Gelbooru server returned error: {$status} - {$message}
err-not-found = Object not found
err-mcp = MCP server error: {$error}
err-response-decode-raw = {$error}; raw response: {$raw}
