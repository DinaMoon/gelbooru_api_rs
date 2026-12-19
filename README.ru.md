# Gelbooru API Wrapper for Rust

[![Crates.io](https://img.shields.io/crates/v/gelbooru_api_rs.svg)](https://crates.io/crates/gelbooru_api_rs)
[![Documentation](https://docs.rs/gelbooru_api_rs/badge.svg)](https://docs.rs/gelbooru_api_rs)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

**Русский** | [English](README.en.md)

Асинхронная, типобезопасная и отказоустойчивая библиотека на Rust для полноценного взаимодействия с API платформы [Gelbooru](https://gelbooru.com).

Этот крейт спроектирован с упором на строгую типизацию данных, безопасность работы с памятью и стабильность сетевого слоя при написании высоконагруженных парсеров, ботов или архиваторов контента.

## ✨ Ключевые особенности

* **Полное покрытие ключевых эндпоинтов**: Работа с постами (`index.php?s=post`), метаданными тегов (`index.php?s=tag`) и автодополнением (`page=autocomplete2`).
* 🚦 **Многоуровневый Rate Limiting**: Встроенная превентивная защита от банов со стороны серверов Gelbooru. Библиотека использует адаптивный алгоритм Token Bucket на базе `governor` для параллельного контроля лимитов (по умолчанию 5 RPS / 90 RPM), предотвращая отправку лишних запросов до ожидания сетевого окна.
* 🔄 **Отказоустойчивость (Retries)**: Автоматическая обработка временных сбоев сети и ошибок сервера с настраиваемым экспоненциальным бэкоффом (Exponential Backoff) на уровне middleware-цепочки.
* 🔐 **Защита секретов в памяти и `.session`-сессии**: Ключ авторизации `GELBOORU_API_KEY` скрывается с помощью `SecretString` из `secrecy`, а учётные данные и `base_url` разных Booru-инстансов (Gelbooru, Rule34, Safebooru) можно сохранять в `.session`-файлах через `FileSessionStore` и `SessionManager` (`client.session()`).
* 🎯 **Гибкий Fluent-конструктор фильтров**: Типобезопасная сборка сложных поисковых запросов `PostFilters` с использованием `SearchTag`. Поддерживаются:
  * Логическое отрицание (`not()`) и подстановочные знаки (`wildcard()`).
  * Сравнения числовых значений (`Comparison` для ID, Score, размеров сторон).
  * Специальные правила поиска: по рейтингу (`Rating`), MD5-хэшу, автору, источнику.
  * Управление сортировками, включая детерминированную случайную сортировку с сидом (`sort_random_with_seed`).
* 🧪 **Автоматический сброс оффсета по ID (Feature `experimental`, включена по умолчанию)**:
  Прозрачный обход ограничения Gelbooru (`Too deep` при `offset > 1_000`) через курсорную пагинацию `id:<` / `id:<=` / `id:>` / `id:>=` как в `PostsRoutes::get_list`, так и в последовательном пагинаторе `PostPaginator` (порог настраивается через `with_offset_limit` / `set_offset_limit`).
* 🛡️ **Расширяемые перечисления и строгий аудит схемы (`strict-schema`)**:
  В проде неизвестные строковые значения рейтингов и статусов безопасно попадают в `Other(String)`, а при включении `strict-schema` Serde мгновенно выявляет любые изменения схемы сервера в тестах.
* 💾 **Потоковое скачивание с контролем прогресса (Feature `download`)**: Модуль `Downloader` обеспечивает безопасную запись файлов на диск через `.bak`-файлы с последующим атомарным переименованием. Включает коллбеки для трекинга скорости скачивания и прогресса в байтах.
* 🧩 **Двунаправленная поддержка XML/JSON**: Стандартизированный контейнер ответов `GelbooruResponse<T>` со 100% обратимостью сериализации (Fidelity Round-Trip) и экспортом в форматированный XML через `GelbooruXmlView<T>`.
* 🤖 **Встроенный MCP-сервер (Feature `mcp`, включена по умолчанию)**: Готовый сервер Model Context Protocol на базе `rmcp` (`client.mcp()` / `client.mcp_builder()`) со 100% покрытием API Gelbooru, гибкими политиками безопасности и простым встраиванием в любое приложение.

## 📦 Установка

Добавьте зависимость в ваш `Cargo.toml`:

```toml
[dependencies]
gelbooru_api_rs = "0.7.0"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

### Включение дополнительных возможностей

По умолчанию активны фичи `experimental` и `mcp`. Для использования модуля асинхронного скачивания файлов активируйте фичу `download`:

```toml
[dependencies]
gelbooru_api_rs = { version = "0.7.0", features = ["download"] }
```

Доступные фичи:
* `mcp` *(включена по умолчанию)* — встроенный MCP-сервер (`gelbooru_api_rs::mcp`) поверх `rmcp` и `base64`;
* `experimental` *(включена по умолчанию)* — автоматический сброс оффсета через ID-курсор (`id:<` / `id:>`) и `PostPaginator`;
* `download` — модуль потокового скачивания медиафайлов `Downloader`;
* `strict-schema` — отключает `Other(String)` в `Rating` и `PostStatus` для строгого аудита схемы в тестах;
* `mutating-tests` — разрешает выполнение мутирующих операций в живых `fetch_`-тестах (единый стандарт с `shikimori_api`).

## 🚀 Использование

### 1. Поиск постов с расширенной фильтрацией

Библиотека позволяет собирать сложные запросы к поисковой строке Gelbooru через цепочку методов, проверяя инварианты на этапе компиляции.

```rust,no_run
use gelbooru_api_rs::{GelbooruClient, Result};
use gelbooru_api_rs::api::enums::{Rating, SortField, SortOrder};
use gelbooru_api_rs::api::filters::{Comparison, PostFilters, SearchTag};

#[tokio::main]
async fn main() -> Result<()> {
    // Инициализация клиента с авторизацией
    let client = GelbooruClient::builder()
        .with_auth(
            "your_api_key_here",
            "your_user_id_here",
        )
        .build();

    println!("--- 🔍 Поиск HD-артов с высоким рейтингом безопасности ---");

    // Построение фильтра
    let filters = PostFilters::new()
        .with_tags(&["landscape", "clouds"])
        .with_filter(SearchTag::exclude("blue_sky")) // Исключить тег
        .with_filter(SearchTag::rating(Rating::General)) // Только безопасный контент (General)
        .with_filter(SearchTag::width(Comparison::GreaterOrEqual, 1920)) // Разрешение от Full HD
        .with_filter(SearchTag::score(Comparison::Greater, 15)) // Рейтинг на сайте выше 15
        .with_filter(SearchTag::sort(SortField::Score, SortOrder::Desc)) // Сортировка по убыванию Score
        .with_limit(3);

    // Выполнение запроса
    let response = client.api().posts().get_list(filters).await?;

    println!("Найдено всего в базе: {}", response.attributes.count);
    for post in response.data {
        println!("ID: {} | {}x{} | Score: {}", post.id, post.width, post.height, post.score);
        println!("URL файла: {}", post.file_url);
        println!("Теги: {:?}", post.tags);
        println!("----------------------------------------");
    }

    Ok(())
}
```

### 2. Бесшовная глубокая пагинация за предел стены оффсета (`experimental`)

```rust,no_run
use gelbooru_api_rs::{GelbooruClient, Result};
use gelbooru_api_rs::api::filters::PostFilters;

#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::default();

    // Автоматический курсорный пагинатор сбрасывает pid через id:< при приближении к стене оффсета
    let mut paginator = client.api().posts().paginate(
        PostFilters::new().with_tags(&["1girl"]).with_limit(100),
    );

    if let Some(page) = paginator.next_page().await? {
        println!("Получено постов на странице: {}", page.data.len());
    }

    Ok(())
}
```

### 3. Поиск и автодополнение тегов

Работа с метаданными тегов напрямую через API.

```rust,no_run
use gelbooru_api_rs::{GelbooruClient, Result};
use gelbooru_api_rs::api::enums::{SortOrder, TagSortField};
use gelbooru_api_rs::api::filters::TagFilters;

#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::builder().build(); // Анонимный клиент без авторизации

    // 1. Поиск тегов по маске (LIKE)
    let tag_filters = TagFilters::new()
        .with_name_pattern("rust%")
        .with_sorting(TagSortField::Count)
        .with_order(SortOrder::Desc)
        .with_limit(5);

    let tags_response = client.api().tags().get_list(tag_filters).await?;
    for tag in tags_response.data {
        println!("Тег: {} (Постов: {}, ID: {})", tag.name, tag.count, tag.id);
    }

    // 2. Быстрое автодополнение по началу строки
    let suggestions = client.api().tags().autocomplete("1girl", 5).await?;
    for item in suggestions {
        println!("Предложение: {} ({})", item.value, item.post_count);
    }

    Ok(())
}
```

### 4. Асинхронное скачивание файлов с прогрессом (Feature `download`)

Использование модуля `Downloader` для эффективной потоковой загрузки файлов с возможностью интеграции в кастомные пользовательские интерфейсы.

```rust,no_run
#[cfg(feature = "download")]
use gelbooru_api_rs::{GelbooruClient, Result};
#[cfg(feature = "download")]
use gelbooru_api_rs::download::DownloadProgress;
#[cfg(feature = "download")]
use std::path::Path;

#[cfg(feature = "download")]
#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::builder().build();

    // 1. Получаем пост
    let post = client.api().posts().get_by_id(12582330).await?;

    // 2. Инициализируем Downloader и скачиваем файл
    let downloader = client.downloader();
    let download_dir = Path::new("./downloads");

    let result = downloader.download_post(&post, download_dir, Some(|progress| {
        match progress {
            DownloadProgress::Started { total_size } => {
                match total_size {
                    Some(size) => println!("Загрузка началась. Общий размер файла: {} байт", size),
                    None => println!("Загрузка началась. Размер файла неизвестен"),
                }
            }
            DownloadProgress::Transferred { delta } => {
                // Вызывается на каждый полученный чанк данных
                println!("Получено {} байт", delta);
            }
        }
    })).await?;

    println!("\nФайл успешно сохранен по пути: {:?}", result.path);
    println!("Новый файл: {}, Размер: {} байт", result.is_new, result.size);

    Ok(())
}

#[cfg(not(feature = "download"))]
fn main() {
    println!("Для работы примера запустите сборку с фичей: cargo run --features download");
}
```

### 5. Встроенный MCP-сервер (`mcp`)

```rust,no_run
use gelbooru_api_rs::GelbooruClient;

#[tokio::main]
async fn main() -> gelbooru_api_rs::Result<()> {
    let client = GelbooruClient::default();

    // Запуск standalone MCP-сервера поверх stdin/stdout
    client.mcp().serve_stdio().await?;
    Ok(())
}
```

Для тонкой настройки (префикс имён инструментов, фильтрация групп, политики мутаций, файлового ввода-вывода и лимит размера скачивания) используйте `client.mcp_builder()`, а также готовые примеры `examples/mcp_stdio_server.rs` и `examples/mcp_host_integration.rs`.

### 6. Сохранение `.session`-файлов для нескольких Booru (`FileSessionStore`)

```rust,no_run
use gelbooru_api_rs::{FileSessionStore, GelbooruClient, Result, Session};

#[tokio::main]
async fn main() -> Result<()> {
    let client = GelbooruClient::builder()
        .with_base_url("https://api.rule34.xxx")
        .with_session_store(FileSessionStore::new("rule34.session"))
        .build();

    let session = Session::new("your_api_key", "your_user_id")
        .with_base_url("https://api.rule34.xxx/")
        .with_label("rule34");
    client.set_session(Some(session), true).await;

    // Восстановление клиента с базовым URL и ключами из файла
    let restored = GelbooruClient::from_session_file("rule34.session").await?;
    restored.ensure_authorized()?;
    Ok(())
}
```

Подробный пример переключения нескольких профилей доступен в `examples/session_manage.rs`.

## 🧪 Тестирование

Локальные юнит-, док- и Fidelity-тесты на статических фикстурах:

```powershell
cargo test --all-features
```

Живые сетевые `fetch_`-тесты со строгим аудитом схемы (`strict-schema`):

```powershell
$env:RUST_LOG="debug"; cargo test fetch_ --features experimental,strict-schema --release -- --ignored --test-threads=1
```

## 📂 Архитектурная структура

Взаимодействие со всеми эндпоинтами Gelbooru логически разделено по изолированным роутам:

* `client.api().posts()` — Управление ресурсами постов:
  * `.get_list(filters)` — Запрос списка постов с поддержкой пагинации, лимитов, кастомных фильтров и автоматического сброса оффсета по ID.
  * `.get_by_id(id)` — Быстрое получение конкретного поста по его ID.
  * `.paginate(filters)` — *(Фича `experimental`)* Курсорный пагинатор `PostPaginator`.
* `client.api().tags()` — Управление ресурсами метаданных:
  * `.get_list(filters)` — Поиск, фильтрация и пагинация тегов по именам, маскам или диапазонам ID.
  * `.autocomplete(term, limit)` — Вызов оптимизированного эндпоинта автодополнения.
* `client.session()` — Менеджер сессий [`SessionManager`] для сохранения, загрузки и очистки учётных данных через [`SessionStore`] / [`FileSessionStore`].
* `client.downloader()` — *(Фича `download`)* Модуль асинхронного скачивания файлов с соблюдением общих таймаутов и ограничений сетевых RPS/RPM клиента.
* `client.mcp()` / `client.mcp_builder()` — *(Фича `mcp`, по умолчанию)* Встроенный MCP-сервер (`GelbooruMcpServer`) со 100% покрытием постов, тегов, пагинации, загрузки медиафайлов и конфигурации клиента.

## ⚙️ Тонкая настройка лимитов (Rate Limiting)

Вы можете переопределить стандартные настройки защиты от блокировок прямо во время выполнения программы без пересоздания клиента:

```rust
use gelbooru_api_rs::GelbooruClient;
use std::time::Duration;

let client = GelbooruClient::builder().build();

// Сбросить лимиты и выставить свои: 10 запросов в секунду и 150 в минуту
client.set_requests_per_second(10);
client.set_requests_per_minute(150);

// Либо задать кастомное правило в один вызов
client.set_limit(5, Duration::from_secs(2)); // Не более 5 запросов каждые 2 секунды
```

## 📄 Лицензия

Этот проект распространяется под двойной лицензией на ваш выбор: [MIT](LICENSE-MIT) или [Apache-2.0](LICENSE-APACHE).
