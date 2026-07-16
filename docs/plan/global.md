# Глобальный план разработки

**Дата:** 2026-07-16
**Статус:** в работе

---

## Этапы

| Этап | Название | Статус | Спецификация | Зависимости |
|------|----------|--------|-------------|-------------|
| **00** | Архитектурные решения и проектирование | 🟢 выполнено | — | — |
| **01** | Инициализация проекта: Rust-крейт + Python-обёртка (maturin) | 🟢 выполнено | [00001-project-init.md](00001-project-init.md) | Этап 00 |
| **02** | Базовый парсинг: xref, объекты, потоки | 🟢 выполнено | [00002-basic-parsing.md](00002-basic-parsing.md) | Этап 01 |
| **03** | Извлечение базовых элементов: текст, пути, изображения | 🟢 выполнено | [00003-element-extraction.md](00003-element-extraction.md) | Этап 02 |
| **04** | Python-обёртка: Pythonic API, type conversions | 🟢 выполнено | [00004-pythonic-api.md](00004-pythonic-api.md) | Этап 02, 03 |
| **05** | Визуализация: matplotlib-демонстрации | ⚪ запланировано | [00005-visualization.md](00005-visualization.md) | Этап 03, 04 |
| **06** | Оптимизация: распараллеливание, SIMD, бенчмарки | ⚪ запланировано | TBD | Этап 03 |
| **07** | CI/CD, тесты, публикация на PyPI | ⚪ запланировано | TBD | Этап 05 |

---

## Этап 00: Архитектурные решения (выполнено)

**Результаты:**
- [ADR-00001](../project/adr/00001-language-choice.md) — Выбор языка: Rust + PyO3 + maturin
- [Модель данных: PDF Document](../project/models/pdf-document.md)
- [API-спека: Python-интерфейс](../project/api/parser-api.md)
- [Архитектура проекта](../project/architecture.md)
- [Исследование: выбор языка](../../research/language-choice.md)
- [Трекер исследовательских вопросов](../project/research.md)

## Этап 01: Инициализация проекта (следующий)

Задачи:
1. Создать workspace-level `Cargo.toml` с крейтами `pdf-core` и `python`
2. Создать `pyproject.toml` с maturin-конфигурацией
3. Настроить `pdf-core/Cargo.toml` с зависимостями (lopdf или pdf-syntax, flate2, rayon, memchr)
4. Настроить `python/Cargo.toml` с pyo3
5. Создать структуру директорий согласно `architecture.md`
6. `maturin develop` — сборка и проверка что Python видит пакет
7. Написать минимальный `demo/demo_hello.py` — `import pager_pdf_parser; print(pager_pdf_parser.__version__)`

Спецификация: [00001-project-init.md](00001-project-init.md)

## Этап 03: Извлечение базовых элементов (выполнено)

Задачи:

### Wave 1 — независимые компоненты (параллельно)
1. Токенизатор content stream (`pdf_core/src/elements/operations.rs`) — парсинг операторов и операндов
2. Graphics state machine (`pdf_core/src/elements/graphics_state.rs`) — стек q/Q, отслеживание CTM/цвета/шрифтов
3. Структуры элементов (`text.rs`, `path.rs`, `image.rs`) — модели TextElement/PathElement/ImageElement

### Wave 2 — ядро экстракции (последовательно)
4. Экстрактор (`pdf_core/src/elements/extractor.rs`) — обход операторов, наполнение элементов
5. Разрешение Image XObjects из ресурсов страницы

### Wave 3 — интеграция (параллельно)
6. Python-биндинги для элементов (`python/src/lib.rs` + `Page.elements()/text()/paths()/images()`)
7. Демо-скрипт `demo/demo_elements.py`
8. Юнит-тесты токенизатора и интеграционные тесты

Спецификация: [00003-element-extraction.md](00003-element-extraction.md)

## Этап 04: Pythonic API — рефакторинг биндингов, иерархия классов, исключения, enums

Задачи:

### Wave 1 — независимые типы (параллельно)
1. `PDFParseError` + `ContentStream` + `Operation` (`python/src/error.rs`, `python/src/content_stream.rs`) — кастомное исключение и классы контент-стрима
2. Python-side IntEnum + `__init__.py` (`python/pager_pdf_parser/__init__.py`) — ElementType, PathType, ре-экспорты

### Wave 2 — рефакторинг + иерархия (последовательно)
3. Разбиение `lib.rs` на модули (`python/src/{document, page, elements, conversion}.rs`) — чистый рефакторинг
4. Иерархия `PageElement` → `TextElement/PathElement/ImageElement` через `#[pyclass(extends=)]` — переписывание элементов
5. `parse()`, `Document.pages`/`__getitem__`/`is_encrypted`/`header`, `Page.crop_box` — Pythonic-фичи

### Wave 3 — демо, тесты (параллельно)
6. Обновление демо-скриптов + `demo/demo_pythonic_api.py`
7. Python unit-тесты `tests/test_pythonic_api.py`

Спецификация: [00004-pythonic-api.md](00004-pythonic-api.md)

## Этап 05: Визуализация — matplotlib-демонстрации (запланирован)

Задачи:

### Wave 1 — ядро визуализации
1. Модуль `pager_pdf_parser/visualization/__init__.py` — `render_page()`, `render_element()`, `render_document()`, `print_page_text()`, приватные хелперы `_render_text`/`_render_path`/`_render_image`

### Wave 2 — демо, зависимости, тесты, документация (параллельно)
2. `demo/demo_render.py` — CLI-демо: интерактивный просмотрщик с листанием страниц и консольным выводом текста
3. `pyproject.toml` — опциональная зависимость `[viz]`: `matplotlib>=3.5`, `Pillow>=9.0`
4. `tests/test_visualization.py` — smoke-тесты отрисовки с неинтерактивным backend Agg (минимум 8 тестов)
5. `docs/project/flows/visualization-flow.md` — документирование потока данных PDF → matplotlib

Спецификация: [00005-visualization.md](00005-visualization.md)
