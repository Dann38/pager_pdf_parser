# Pager PDF Parser

Низкоуровневая библиотека для извлечения базовых элементов из PDF-документов. Ядро на Rust, Python-обёртка через PyO3/maturin.

## Установка

```bash
python -m venv .venv
source .venv/bin/activate
pip install maturin
maturin develop
```

## Быстрый старт

```python
import pager_pdf_parser

print(pager_pdf_parser.__version__)
```

## Структура проекта

- `pdf_core/` — Rust-крейт с ядром парсинга PDF
- `python/` — PyO3-обёртка для Python
- `demo/` — демонстрационные скрипты
- `tests/` — тесты и фикстуры
- `docs/` — документация, ADR, планы

## Требования

- Rust 1.97+
- Python 3.8+
- maturin 1.0+

## Визуализация (опционально)

Для демонстрационной отрисовки PDF-страниц через matplotlib:

```bash
pip install -e ".[demo]"
python demo/demo_render.py document.pdf
```

Подробнее: `python demo/demo_render.py --help`
