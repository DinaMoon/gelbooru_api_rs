# --- Offset Bypass & Cursor Pagination ---
gelbooru-offset-bypass-reactive-fallback = ⚠️ [Offset Bypass] Неожиданная стена оффсета при pid={$pid}; реактивный откат окна до max_safe_pid={$max_safe_pid}
gelbooru-offset-bypass-incompatible-sort = ⚠️ Автоматический сброс оффсета по ID несовместим с не-ID сортировкой (score/rating/random); выполняю стандартный запрос.
gelbooru-offset-bypass-shrink-window = ⚠️ [Offset Bypass] Стена оффсета на границе окна; уменьшаем max_safe_pid до {$max_safe_pid}
gelbooru-offset-bypass-cursor-reset = 🧪 [Offset Bypass] Сброс оффсета по курсору id:{$direction}{$pivot} (осталось страниц: {$remaining})
gelbooru-expect-boundary-non-empty = Внутренний инвариант: граничный ответ boundary_resp проверен на непустоту выше.

# --- PostPaginator ---
gelbooru-paginator-window-reset = 🧪 [PostPaginator] Достигнут предел окна ({$pages} стр.), сброс через id:{$direction}{$pivot}
gelbooru-paginator-reactive-reset = 🧪 [PostPaginator] Реактивный сброс после Too deep через id:{$direction}{$pivot}

# --- Search Filters ---
gelbooru-filter-wildcard-unsupported = Оператор '*' не поддерживается для этого типа тега. Игнорирую.
gelbooru-filter-random-seed-out-of-range = Seed для рандомной сортировки должен быть от 0 до 10000. Передан: {$seed}. Gelbooru может проигнорировать его.

# --- Client, Auth & Session ---
gelbooru-session-saved-to-disk = 💾 Сессия успешно сохранена на диске: {$path}
gelbooru-session-deleted-from-disk = 🗑️ Файл сессии удален с диска: {$path}
gelbooru-session-load-failed = ⚠️ Не удалось загрузить сессию из '{$path}': {$error}
gelbooru-session-save-failed = ⚠️ Не удалось сохранить сессию: {$error}
gelbooru-session-base-url-mismatch = ⚠️ Базовый URL сохранённой сессии ({$session_url}) отличается от базового URL клиента ({$client_url}).
gelbooru-err-invalid-base-url = Невалидный базовый URL '{$url}': {$error}
gelbooru-err-auth-required = Требуется авторизация. Вызовите client.session().load() или client.set_auth()
gelbooru-err-session-load-task = Ошибка выполнения фоновой задачи загрузки сессии
gelbooru-err-session-save-task = Ошибка выполнения фоновой задачи сохранения сессии
gelbooru-err-session-clear-task = Ошибка выполнения фоновой задачи очистки сессии
gelbooru-err-non-hierarchical-url = неиерархический URL
gelbooru-err-invalid-session-url = невалидный URL в файле сессии
gelbooru-err-env-missing-both = Отсутствуют обязательные переменные окружения: GELBOORU_API_KEY и GELBOORU_USER_ID
gelbooru-err-env-missing-key = Отсутствует обязательная переменная окружения: {$var}

# --- Ожидания тестов ---
gelbooru-expect-build-url = Не удалось построить URL
gelbooru-expect-fetch-post-by-id = Не удалось получить пост по ID
gelbooru-expect-fetch-post-list = Не удалось получить список постов с сервера
gelbooru-expect-fetch-reference-post = Не удалось получить эталонный пост 12582330
gelbooru-expect-download-post-media = Ошибка скачивания медиафайла поста
gelbooru-expect-verify-download-cache = Ошибка повторной проверки локального кэша
gelbooru-expect-fetch-tag-list = Не удалось получить список тегов с сервера
gelbooru-expect-fetch-raw-tag-list = Не удалось получить сырой JSON списка тегов
gelbooru-expect-serialize-tag-response = Не удалось сериализовать GelbooruResponse<Tag>
gelbooru-expect-fetch-autocomplete = Не удалось получить подсказки автодополнения
gelbooru-expect-fetch-raw-autocomplete = Не удалось получить сырой JSON автодополнения
gelbooru-expect-serialize-autocomplete = Не удалось сериализовать Vec<AutocompleteResult>
gelbooru-expect-fetch-raw-post-list = Не удалось получить сырой JSON списка постов
gelbooru-expect-serialize-post-response = Не удалось сериализовать GelbooruResponse<Post>
gelbooru-expect-fetch-raw-post = Не удалось получить сырой JSON поста
gelbooru-expect-serialize-post = Не удалось сериализовать Post
gelbooru-expect-request-md5-filter = Ошибка запроса по фильтру md5
gelbooru-expect-fetch-raw-md5 = Не удалось получить сырой JSON md5-фильтра
gelbooru-expect-serialize-md5-response = Не удалось сериализовать md5 ответ
gelbooru-expect-request-rating-sort = Ошибка запроса по фильтру rating + sort:id:desc
gelbooru-expect-offset-wall-error = Ожидалась ошибка стены оффсета Too deep при отключенном обходе
gelbooru-expect-offset-bypass-success = Обход стены оффсета через ID-курсор должен завершаться успешно
gelbooru-expect-load-page = Ошибка загрузки страницы {$page}
gelbooru-expect-page-non-empty = Страница {$page} не должна быть пустой
