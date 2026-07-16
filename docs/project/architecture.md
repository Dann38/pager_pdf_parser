# Архитектура проекта: Pager PDF Parser

**Дата:** 2026-07-16
**Версия:** 1.0

---

## Обзор

Pager PDF Parser — двухуровневая библиотека для низкоуровневого извлечения базовых элементов из PDF:

```
┌──────────────────────────────────────────────────┐
│             PYTHON (внешний слой)                 │
│  ┌─────────────┐ ┌──────────────┐ ┌───────────┐ │
│  │  matplotlib │ │   примеры    │ │   CLI     │ │
│  │  визуал-ция │ │   (demo/)   │ │  вывод    │ │
│  └──────┬──────┘ └──────┬───────┘ └─────┬─────┘ │
│         │               │               │        │
│  ┌──────┴───────────────┴───────────────┴─────┐  │
│  │        pager_pdf_parser (PyO3 wrapper)     │  │
│  │  ┌──────────────────────────────────────┐  │  │
│  │  │  Document.parse() → Page.elements()  │  │  │
│  │  │  Pythonic API, type conversions      │  │  │
│  │  └──────────────────────────────────────┘  │  │
│  └──────────────────┬────────────────────────┘  │
└─────────────────────┼───────────────────────────┘
                      │ PyO3 FFI (zero-copy)
┌─────────────────────┼───────────────────────────┐
│             RUST (ядро парсинга)                 │
│  ┌──────────────────┴────────────────────────┐  │
│  │              pdf_core (lib)               │  │
│  │  ┌──────────┐ ┌────────┐ ┌─────────────┐ │  │
│  │  │  parser  │ │ objects│ │  elements   │ │  │
│  │  │  (xref,  │ │ (Dict, │ │  (Text,     │ │  │
│  │  │  streams)│ │ Stream)│ │   Path, Img)│ │  │
│  │  └──────────┘ └────────┘ └─────────────┘ │  │
│  │  ┌──────────────────────────────────────┐ │  │
│  │  │  lazy parsing, zero-copy, Rayon      │ │  │
│  │  │  flate2 (zlib), memchr (SIMD)        │ │  │
│  │  └──────────────────────────────────────┘ │  │
│  └──────────────────────────────────────────┘  │
└────────────────────────────────────────────────┘
```

## Ключевые архитектурные решения

| ID | Решение | Документ |
|----|---------|----------|
| ADR-00001 | Ядро на Rust, Python-обёртка через PyO3/maturin | [ADR-00001](adr/00001-language-choice.md) |
| ADR-00002 | Выбор базового PDF-крейта (следующий) | TBD |
| ADR-00003 | Стратегия работы с памятью (lazy, zero-copy) | TBD |

## Структура проекта

```
pager_pdf_parser/
├── pdf_core/                     # Rust-крейт (ядро)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs                # Публичный API крейта
│       ├── parser/               # Парсинг PDF-структуры
│       │   ├── mod.rs
│       │   ├── document.rs       # Document, загрузка
│       │   ├── xref.rs           # Кросс-ссылки
│       │   └── stream.rs         # Content streams, декомпрессия
│       ├── objects/              # Объектная модель PDF
│       │   ├── mod.rs
│       │   ├── primitives.rs     # Null, Bool, Int, Name, String, etc.
│       │   ├── dict.rs           # Dictionary
│       │   ├── stream.rs         # Stream object
│       │   └── reference.rs      # Косвенные ссылки
│       ├── elements/             # Извлечённые элементы
│       │   ├── mod.rs
│       │   ├── text.rs           # TextElement
│       │   ├── path.rs           # PathElement
│       │   └── image.rs          # ImageElement
│       ├── page.rs               # Page
│       └── error.rs              # Типы ошибок
├── python/                       # Python-обёртка (PyO3)
│   └── src/
│       ├── lib.rs                # PyO3-экспорты
│       ├── document.rs           # PyDocument
│       ├── page.rs               # PyPage
│       ├── elements.rs           # PyElement обёртки
│       └── error.rs              # PyPDFError
├── demo/                         # Демонстрации
│   ├── demo_parser.py            # Базовый парсинг
│   ├── demo_elements.py          # Извлечение элементов
│   └── demo_render.py            # Визуализация через matplotlib
├── tests/                        # Тесты
│   ├── test_document.py
│   ├── test_page.py
│   └── fixtures/                 # Тестовые PDF
├── docs/                         # Документация
│   ├── project/
│   │   ├── adr/
│   │   ├── api/
│   │   ├── models/
│   │   └── flows/
│   ├── research/
│   └── plan/
├── pyproject.toml                # Python build (maturin)
├── Cargo.toml                    # Workspace-level Cargo
├── AGENTS.md
└── README.md
```

## Технологический стек

| Слой | Технология | Обоснование |
|------|-----------|-------------|
| **Ядро парсинга** | Rust | Производительность C/C++, безопасность памяти, Cargo |
| **PDF-примитивы** | `lopdf` или `pdf-syntax` | Готовый парсинг xref, объектов, потоков |
| **Декомпрессия** | `flate2` / `zlib-rs` | Нативная zlib-декомпрессия (30-60% времени парсинга) |
| **SIMD-поиск** | `memchr` | Поиск маркеров в бинарном потоке |
| **Параллелизм** | `rayon` | Параллельная обработка страниц |
| **Python-биндинги** | `pyo3` + `maturin` | Промышленный стандарт, автоматические wheels |
| **Визуализация** | `matplotlib` | Де-факто стандарт для 2D-графики в Python |
| **Сборка** | `maturin` | Автоматическая компиляция Rust → Python wheel |

## Поток данных

```
PDF-файл (bytes)
    │
    ▼
Rust: parse_xref()           # 1. Разбор кросс-ссылок
    │  memchr поиск `\nxref`
    ▼
Rust: parse_objects()        # 2. Извлечение объектов (лениво)
    │  flate2 декомпрессия потоков
    ▼
Rust: parse_pages()          # 3. Разбор дерева страниц
    │
    ▼
Rust: extract_elements()     # 4. Content stream → элементы
    │  rayon параллельно по страницам
    ▼
PyO3: → Python objects       # 5. Конвертация в Python-типы
    │  zero-copy где возможно
    ▼
Python: matplotlib           # 6. Визуализация
    │
    ▼
Изображение / окно
```

## Принципы разработки

1. **Lazy parsing** — страницы и content streams парсятся только при запросе. Большой PDF (500MB+) не обязан весь загружаться в память.
2. **Zero-copy slices** — где возможно, Python получает `memoryview` на данные Rust без копирования.
3. **Fail-safe** — повреждённые PDF не роняют библиотеку. Ошибки парсинга изолируются на уровне страницы/объекта.
4. **Простые итерации** — `maturin develop` даёт мгновенную обратную связь при разработке Python-кода.
5. **Понятная документация** — каждый публичный метод имеет docstring, каждый этап разработки описан в `docs/plan/`.
