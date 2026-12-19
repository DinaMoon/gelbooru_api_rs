# --- MCP Server & Transport ---
gelbooru-mcp-instructions = MCP-сервер Gelbooru API. Используйте `posts_search` для поиска постов с тегами, исключениями, диапазонами score/width/height/id, рейтингом и сортировкой; `tags_search` и `tags_autocomplete` — для подбора точных имён тегов; `posts_get` — для полной карточки поста. При необходимости задайте `api_key` и `user_id` через `client_configure` или переменные окружения.
gelbooru-mcp-tool-not-found-config = Инструмент MCP '{$name}' не найден или отключён конфигурацией.
gelbooru-mcp-tool-not-found = Инструмент MCP '{$name}' не найден или отключён.
gelbooru-mcp-stdio-start-error = Ошибка запуска stdio MCP-сервера: {$error}
gelbooru-mcp-io-start-error = Ошибка запуска IO MCP-сервера: {$error}
gelbooru-mcp-task-error = Сбой задачи MCP-сервера: {$error}
gelbooru-mcp-dispatch-call = MCP tools/call: {$exposed} (raw={$raw})

# --- MCP Common Errors & Security Policies ---
gelbooru-mcp-invalid-args = Некорректные аргументы инструмента MCP: {$error}
gelbooru-mcp-invalid-format = Неизвестный формат вывода format='{$format}'. Допустимо: 'json' или 'xml'.
gelbooru-mcp-required-param = Обязательный параметр '{$field}' не задан или пуст.
gelbooru-mcp-mutations-denied = Операция '{$operation}' запрещена политикой безопасности MCP (`allow_mutations = false`).
gelbooru-mcp-file-io-denied = Файловая операция '{$operation}' запрещена политикой безопасности MCP (`allow_file_io = false`).
gelbooru-mcp-path-empty = Путь для операции '{$operation}' не может быть пустым.
gelbooru-mcp-path-parent-dir = Путь '{$path}' для операции '{$operation}' содержит недопустимый переход '..'.
gelbooru-mcp-allowed-dir-unavailable = Разрешённая директория '{$dir}' недоступна: {$error}
gelbooru-mcp-invalid-root-path = Недопустимый корневой путь '{$path}' для операции '{$operation}'.
gelbooru-mcp-path-outside-allowed-dir = Путь '{$path}' для операции '{$operation}' выходит за пределы разрешённой директории '{$dir}'.
gelbooru-mcp-resolve-base-dir-failed = Не удалось определить существующую базовую директорию для пути '{$path}'.
gelbooru-mcp-resolve-parent-dir-failed = Не удалось определить родительский каталог для пути '{$path}'.
gelbooru-mcp-canonicalize-path-failed = Не удалось канонизировать путь '{$path}': {$error}

# --- MCP Tool Validation Errors ---
gelbooru-mcp-limit-positive = Параметр 'limit' должен быть больше 0.
gelbooru-mcp-sort-order-requires-field = Параметр 'sort_order' нельзя передавать без 'sort_field'.
gelbooru-mcp-cursor-comparison-requires-id = Параметр 'cursor_comparison' требует указания 'cursor_id'.
gelbooru-mcp-score-requires-number = Для фильтра 'score' требуется поле 'number'.
gelbooru-mcp-score-out-of-range = Значение score={$value} выходит за пределы i32.
gelbooru-mcp-unknown-filter-kind = Неизвестный тип фильтра kind='{$kind}'.
gelbooru-mcp-unknown-comparison = Неизвестный оператор сравнения '{$op}'. Допустимо: >, >=, <, <=, =.
gelbooru-mcp-filter-requires-number = Для фильтра '{$field}' требуется числовое поле 'number'.
gelbooru-mcp-value-negative = Значение '{$field}'={$value} не может быть отрицательным.
gelbooru-mcp-value-u32-out-of-range = Значение '{$field}'={$value} выходит за пределы беззнакового 32-битного числа.
gelbooru-mcp-rating-empty = Возрастной рейтинг не может быть пустым.
gelbooru-mcp-invalid-rating = Некорректный рейтинг '{$rating}': {$error}
gelbooru-mcp-unknown-sort-field = Неизвестное поле сортировки '{$field}'. Допустимо: {$variants}.
gelbooru-mcp-unknown-sort-order = Неизвестное направление сортировки '{$order}'. Допустимо: {$variants}.
gelbooru-mcp-max-pages-range = Параметр 'max_pages' должен быть в диапазоне 1..={$max}.
gelbooru-mcp-unknown-tag-sort-field = Неизвестное поле сортировки тегов '{$field}'. Допустимо: {$variants}.
gelbooru-mcp-download-size-exceeded = Размер файла ({$size} байт) превышает лимит MCP `max_download_bytes` ({$limit} байт). Используйте 'save_file' / 'save_post' или выберите variant='sample'/'preview'.
gelbooru-mcp-save-post-dir-required = Для action='save_post' требуется параметр 'dir' (или настроенная `allowed_dir`).
gelbooru-mcp-unknown-download-action = Неизвестное действие action='{$action}' для posts_download
gelbooru-mcp-unknown-media-variant = Неизвестный вариант медиа '{$variant}'. Допустимо: 'original', 'sample', 'preview'.
gelbooru-mcp-auth-both-required = Для настройки авторизации Gelbooru требуются оба параметра: 'api_key' и 'user_id'.
gelbooru-mcp-session-store-not-configured = Хранилище сессий не настроено. Задайте `GELBOORU_SESSION_FILE` или подключите `FileSessionStore` в клиенте.

# --- MCP Common Schemas ---
gelbooru-mcp-schema-output-format = Формат вывода ответа: json (по умолчанию) или xml (через GelbooruResponse::to_xml)

# --- MCP Tools: Posts ---
gelbooru-mcp-tool-posts-search-title = Поиск постов Gelbooru
gelbooru-mcp-tool-posts-search-desc = Поиск постов через /index.php?page=dapi&s=post&q=index с полной поддержкой тегов, исключений, рейтингов, сравнений по id/score/width/height, сортировок (включая sort:random), пагинации и экспорта в JSON или XML.
gelbooru-mcp-tool-posts-get-title = Пост Gelbooru по ID
gelbooru-mcp-tool-posts-get-desc = Получает полную карточку конкретного поста Gelbooru по его числовому ID (в формате JSON или XML).
gelbooru-mcp-schema-posts-get-id = Числовой идентификатор поста Gelbooru
gelbooru-mcp-schema-post-tags = Список поисковых тегов (например, ["1girl", "smile"])
gelbooru-mcp-schema-post-exclude-tags = Список исключаемых тегов (добавляет префикс '-')
gelbooru-mcp-schema-post-rating = Возрастной рейтинг поста (`rating:<value>`)
gelbooru-mcp-schema-post-exclude-rating = Исключить указанный возрастной рейтинг (`-rating:<value>`)
gelbooru-mcp-schema-post-md5 = Поиск по MD5-хэшу файла (`md5:<hash>`)
gelbooru-mcp-schema-post-owner = Имя загрузчика (`user:<owner>`)
gelbooru-mcp-schema-post-source = Фильтр по источнику (`source:<value>`)
gelbooru-mcp-schema-post-sort-field = Поле сортировки (`sort:<field>:<order>`)
gelbooru-mcp-schema-post-sort-order = Направление сортировки (по умолчанию `desc`, если задан `sort_field`)
gelbooru-mcp-schema-post-sort-random = Включить случайную сортировку (`sort:random`)
gelbooru-mcp-schema-post-sort-random-seed = Сид для детерминированной случайной сортировки (`sort:random:<seed>`, обычно 0..=10000)
gelbooru-mcp-schema-post-filters = Произвольный список типизированных фильтров SearchTag (включая id/score/width/height с операторами сравнения, negated и wildcard)
gelbooru-mcp-schema-post-filter-kind = Вид поискового фильтра SearchTag
gelbooru-mcp-schema-post-filter-value = Строковое значение для general/exclude/md5/rating/owner/source
gelbooru-mcp-schema-post-filter-comparison = Оператор сравнения для id/score/width/height
gelbooru-mcp-schema-post-filter-number = Числовое значение для id/score/width/height
gelbooru-mcp-schema-post-filter-sort-field = Поле сортировки для kind='sort'
gelbooru-mcp-schema-post-filter-sort-order = Направление сортировки для kind='sort'
gelbooru-mcp-schema-post-filter-seed = Опциональный сид для kind='sort_random'
gelbooru-mcp-schema-post-filter-negated = Добавить префикс исключения '-'
gelbooru-mcp-schema-post-filter-wildcard = Добавить подстановочный знак '*' (для general, md5, owner, source)
gelbooru-mcp-schema-post-id = Точный query-параметр `id` поста
gelbooru-mcp-schema-post-limit = Количество постов на странице (1..=100)
gelbooru-mcp-schema-post-page = Номер страницы пагинации (`pid`, начиная с 0)
gelbooru-mcp-schema-post-cursor-comparison = Оператор ID-курсора (`id:<`, `id:<=`, `id:>`, `id:>=`, `id:`), сбрасывает `pid` в 0
gelbooru-mcp-schema-post-cursor-id = Опорный ID поста для курсора (`experimental`, обычно совместно с cursor_comparison; по умолчанию '<')

# --- MCP Tools: Paginate ---
gelbooru-mcp-tool-posts-paginate-title = Курсорная пагинация постов
gelbooru-mcp-tool-posts-paginate-desc = Выполняет последовательную вычитку до `max_pages` страниц постов через `PostPaginator` с автоматическим обходом стены оффсета (`Too deep`) по ID-курсору.
gelbooru-mcp-schema-paginate-max-pages = Максимальное число страниц для последовательной вычитки через PostPaginator (по умолчанию 2, максимум 20)

# --- MCP Tools: Tags ---
gelbooru-mcp-tool-tags-search-title = Поиск метаданных тегов
gelbooru-mcp-tool-tags-search-desc = Поиск тегов через /index.php?page=dapi&s=tag&q=index по точному имени, списку имён, SQL LIKE-маске (`name_pattern`, например `rust%`), ID, `after_id` и сортировке.
gelbooru-mcp-schema-tag-limit = Максимальное количество тегов
gelbooru-mcp-schema-tag-id = Конкретный числовой ID тега
gelbooru-mcp-schema-tag-after-id = Выбрать теги с ID строго больше указанного
gelbooru-mcp-schema-tag-name = Поиск по точному имени одного тега
gelbooru-mcp-schema-tag-names = Поиск по нескольким точным именам тегов
gelbooru-mcp-schema-tag-name-pattern = Поиск по SQL LIKE-маске (`_` — один символ, `%` — любая подстрока)
gelbooru-mcp-schema-tag-order = Направление сортировки (`asc` или `desc`)
gelbooru-mcp-schema-tag-orderby = Поле сортировки тегов (`date`, `count`, `name`)
gelbooru-mcp-tool-tags-autocomplete-title = Автодополнение тегов
gelbooru-mcp-tool-tags-autocomplete-desc = Быстрый поиск подсказок тегов по начальной строке через /index.php?page=autocomplete2.
gelbooru-mcp-schema-tag-autocomplete-term = Префикс имени тега для поиска подсказок (обязательно)
gelbooru-mcp-schema-tag-autocomplete-limit = Максимальное количество подсказок (по умолчанию 10)

# --- MCP Tools: Media ---
gelbooru-mcp-tool-posts-download-title = Скачивание медиа поста
gelbooru-mcp-tool-posts-download-desc-with-download = Скачивает медиафайл поста Gelbooru по его ID: возвращает содержимое в base64 (`download_base64`), сохраняет выбранный вариант в указанный файл (`save_file`, требует allow_file_io) или сохраняет оригинал через `Downloader` с именем `{"{md5}.{ext}"}` и кэшированием в указанную директорию (`save_post`, требует allow_file_io и фичу `download`).
gelbooru-mcp-tool-posts-download-desc-no-download = Скачивает медиафайл поста Gelbooru по его ID: возвращает содержимое в base64 (`download_base64`) или сохраняет выбранный вариант в указанный файл (`save_file`, требует allow_file_io).
gelbooru-mcp-schema-media-action = Режим загрузки медиафайла
gelbooru-mcp-schema-media-post-id = Числовой ID поста Gelbooru
gelbooru-mcp-schema-media-variant = Вариант изображения для download_base64 и save_file (по умолчанию original)
gelbooru-mcp-schema-media-path = Целевой путь к файлу на диске (обязателен для action='save_file')
gelbooru-mcp-schema-media-dir = Целевая директория для action='save_post' (по умолчанию '.' внутри allowed_dir, если задана)

# --- MCP Tools: Client ---
gelbooru-mcp-tool-client-status-title = Статус клиента Gelbooru
gelbooru-mcp-tool-client-status-desc = Возвращает текущий базовый URL, статус авторизации (с маскированием api_key по умолчанию), лимит буфера ответа, активные фичи сборки и политики безопасности MCP.
gelbooru-mcp-tool-client-configure-title = Настройка клиента Gelbooru
gelbooru-mcp-tool-client-configure-desc = Изменяет параметры работающего GelbooruClient: учётные данные (`api_key`/`user_id` или `clear_auth`), лимиты RPS/RPM или `limits`, таймауты, `max_response_size` и параметры обхода стены оффсета (`experimental`). Требует `allow_mutations = true`.
gelbooru-mcp-schema-client-api-key = API-ключ пользователя Gelbooru (передаётся в паре с user_id)
gelbooru-mcp-schema-client-user-id = Идентификатор пользователя Gelbooru (передаётся в паре с api_key)
gelbooru-mcp-schema-client-clear-auth = Сбросить сохранённые учётные данные авторизации
gelbooru-mcp-schema-client-rps = Лимит запросов в секунду (RPS)
gelbooru-mcp-schema-client-rpm = Лимит запросов в минуту (RPM)
gelbooru-mcp-schema-client-limits = Полная замена правил rate limiting в виде массива {"{ requests, window_secs }"}
gelbooru-mcp-schema-client-timeout-secs = Таймаут HTTP-запросов в секундах
gelbooru-mcp-schema-client-infinite-timeout = Если true — отключает таймаут запросов
gelbooru-mcp-schema-client-max-response-size = Максимальный размер вычитываемого ответа в байтах
gelbooru-mcp-schema-client-offset-bypass = Включить или отключить автоматический обход стены оффсета по ID-курсору
gelbooru-mcp-schema-client-offset-limit = Порог смещения (`pid * limit`) для сброса оффсета по ID
gelbooru-mcp-schema-client-session-label = Необязательная метка профиля сессии (например, "gelbooru" или "rule34")
gelbooru-mcp-schema-client-save-session = Сохранить текущую (или очищенную) сессию в подключённое хранилище SessionStore (например, в .session-файл)
