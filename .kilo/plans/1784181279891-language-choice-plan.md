# План: Выбор языка реализации ядра PDF-парсера

**Дата:** 2026-07-16
**План ID:** 1784181279891-language-choice-plan
**Инициатор:** Architect (запрос пользователя)

---

## Задача

Определить язык программирования для низкоуровневой библиотеки парсинга PDF, которая:
- Будет использоваться из Python (интерфейс, matplotlib-визуализация)
- Должна быть **очень быстрой** (максимальная производительность на бинарном парсинге)

## Результат

**Решение: Rust + PyO3 + maturin.**

Полное обоснование — см. [ADR-00001](../../docs/project/adr/00001-language-choice.md). Кратко:

| Критерий | Rust + PyO3 | C++ + nanobind | Cython | Pure Python |
|----------|-------------|----------------|--------|-------------|
| Производительность | ★★★★★ (5-50×) | ★★★★★ (5-50×) | ★★★☆☆ (2-10×) | ★☆☆☆☆ |
| Безопасность памяти | ★★★★★ | ★★★☆☆ | ★★☆☆☆ | ★★★★★ |
| Python-интеграция | ★★★★★ (maturin) | ★★★★☆ | ★★★☆☆ | ★★★★★ |
| PDF-экосистема | ★★★☆☆ (растёт) | ★★★★★ (зрелая) | ★★☆☆☆ | ★★★★☆ |
| Простота сборки wheels | ★★★★★ | ★★★★☆ | ★★☆☆☆ | ★★★★★ |

**Ключевые аргументы:**
1. Скорость C/C++ без риска сегфолтов на повреждённых PDF
2. PyO3 + maturin — промышленный стандарт (polars, ruff, pydantic-core, tokenizers)
3. Растущая Rust PDF-экосистема: `lopdf`, `pdf-syntax`, `pdf_oxide`, `pdf-extract`
4. Параллелизм через Rayon (обход GIL) — 2-4× дополнительное ускорение на многостраничных документах
5. `maturin build --release` → готовый wheel для PyPI одной командой

## Созданные артефакты

| Артефакт | Путь | Тип |
|----------|------|-----|
| Исследование: сравнение языков | `docs/research/language-choice.md` | research |
| ADR-00001: выбор языка | `docs/project/adr/00001-language-choice.md` | ADR |
| Шаблон ADR | `docs/project/adr/_TEMPLATE.md` | шаблон |
| Модель данных PDF-документа | `docs/project/models/pdf-document.md` | модель |
| API-спека Python-интерфейса | `docs/project/api/parser-api.md` | API-спека |
| Архитектура проекта | `docs/project/architecture.md` | архитектура |
| Глобальный план разработки | `docs/plan/global.md` | план |
| Спецификация этапа 01 | `docs/plan/00001-project-init.md` | план этапа |
| Трекер исследований | `docs/project/research.md` | трекер |

## Структура проекта (запланированная)

```
pager_pdf_parser/
├── pdf_core/          # Rust-крейт: ядро парсинга
│   └── src/
│       ├── parser/    # Парсинг xref, streams
│       ├── objects/   # Объектная модель PDF
│       └── elements/  # Извлечённые элементы
├── python/            # PyO3-обёртка для Python
├── demo/              # Демонстрации с matplotlib
├── tests/             # Тесты + fixtures
├── docs/              # Документация (SDD)
├── pyproject.toml     # maturin build
└── Cargo.toml         # Workspace
```

## Следующий шаг

**Этап 01 — Инициализация проекта** (см. `docs/plan/00001-project-init.md`):
- Создать Cargo workspace с крейтами `pdf_core` + `python`
- Настроить maturin для сборки
- Выбрать базовый PDF-крейт (ADR-00002)
- `maturin develop` → `import pager_pdf_parser`

---

## Резюме для пользователя

Ядро библиотеки (парсинг PDF) пишется на **Rust**. Причина: нужна скорость C/C++ (5-50x быстрее Python), но с гарантией безопасности памяти — PDF-файлы часто битые, сегфолты недопустимы. Python используется для интерфейса и визуализации (matplotlib). Связка через PyO3 + maturin, что даёт сборку Python wheels одной командой и автоматическую дистрибуцию.

Весь анализ с детальным сравнением альтернатив — в `docs/project/adr/00001-language-choice.md` и `docs/research/language-choice.md`.
