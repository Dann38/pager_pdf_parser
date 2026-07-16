# Исследовательские вопросы

## Этап 1: Выбор языка и технологии

| Статус | Вопрос | Результаты |
|--------|--------|------------|
| 🟢 | Какой язык программирования выбрать для низкоуровневой PDF-библиотеки с Python-биндингами? | [Полный анализ](research/language-choice.md) |
| 🟢 | Какие крейты Rust существуют для парсинга PDF? (lopdf, pdf-rs, pdf_oxide, etc.) | [Сравнительная таблица в language-choice.md](research/language-choice.md#1-экосистема-rust-для-парсинга-pdf) |
| 🟢 | Какие зрелые C/C++ библиотеки PDF существуют? (qpdf, PDFium, MuPDF, Poppler) | [Анализ в language-choice.md](research/language-choice.md#2-cc-библиотеки-для-pdf) |
| 🟢 | Насколько зрела экосистема PyO3/maturin для сборки Python-пакетов из Rust? | [Анализ в language-choice.md](research/language-choice.md#pyo3--maturin-для-python-пакетов-из-rust) |
| 🟢 | Какие бенчмарки производительности существуют между Python/Rust/C для парсинга PDF? | [Сравнение в language-choice.md](research/language-choice.md#3-сравнение-производительности) |
| 🟢 | В чём узкие места производительности pypdf, pdfplumber, pikepdf? | [Анализ в language-choice.md](research/language-choice.md#4-существующие-python-pdf-библиотеки-и-их-узкие-места) |
| 🟢 | Какие операции в парсинге PDF самые медленные? | [Таблица с долями времени](research/language-choice.md#самые-медленные-операции-в-парсинге-pdf) |
| 🟢 | Можно ли использовать SIMD/параллелизм для парсинга PDF? | [Анализ в language-choice.md](research/language-choice.md#simd-и-параллелизм) |
| 🟢 | Как сравнить maturin, ctypes, Cython по developer experience? | [Сводная таблица FFI-подходов](research/language-choice.md#6-сравнение-ffi-подходов) |

## Этап 2: Архитектура и проектирование (следующие)

| Статус | Вопрос | Результаты |
|--------|--------|------------|
| 🔴 | Как спроектировать объектную модель для базовых элементов PDF? | TBD |
| 🔴 | Как организовать lazy parsing для больших PDF (>100MB)? | TBD |
| 🔴 | Какой API должен быть у Python-биндингов? | TBD |

## Этап 3: Интеграция с визуализацией (следующие)

| Статус | Вопрос | Результаты |
|--------|--------|------------|
| 🟢 | Как интегрировать отрисовку базовых элементов (рендеринг в canvas/svg)? | Отрисовка через matplotlib с bbox-подходом для путей (упрощённый, без CTM), `ax.invert_yaxis()` для системы координат PDF. Реализация: [`../demo/demo_render.py`](../demo/demo_render.py) |
| 🟢 | Какие библиотеки визуализации использовать для демонстраций? | **matplotlib** 3.5+ для отрисовки, **Pillow** 9.0+ для декодирования изображений. Установка: `pip install pager_pdf_parser[demo]` |
