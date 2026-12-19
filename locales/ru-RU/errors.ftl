# Общие системные ключи (err-middleware, err-network, err-parse, err-io, err-config, err-unauthorized)
# предоставляются встроенным словарём ядра moonclient.

# --- Gelbooru Specific Errors ---
err-xml-parse = Ошибка парсинга XML: {$error}
err-xml-serialize = Ошибка сериализации XML: {$error}
err-xml-error = Ошибка работы с XML: {$error}
err-gelbooru-api-error = Сервер Gelbooru вернул ошибку: {$status} - {$message}
err-not-found = Объект не найден
err-mcp = Ошибка MCP-сервера: {$error}
err-response-decode-raw = {$error}; сырой ответ: {$raw}
