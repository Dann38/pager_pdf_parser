# Этап 05: Визуализация — matplotlib-демонстрации

**Статус:** ⚪ запланировано
**Дата создания:** 2026-07-16
**Зависимости:** Этап 03 (извлечение элементов), Этап 04 (Pythonic API)
**Связанные документы:**
- [API-спека: Python-интерфейс](../project/api/parser-api.md) — целевой сценарий с matplotlib
- [Модель данных: PDF Document](../project/models/pdf-document.md)
- [Архитектура проекта](../project/architecture.md)
- [Глобальный план](global.md)

---

## Вход

- **Python API полностью реализован (Этап 04):** `parse()`, `Document`, `Page`, `PageElement` → `TextElement`/`PathElement`/`ImageElement`, `ElementType`, `PathType`.
- **Элементы содержат полные данные для отрисовки (Этап 03):**
  - `TextElement`: `text`, `font_name`, `font_size`, `color` (RGB 0..1), `position` (x,y), `matrix` (6 floats), `bbox`.
  - `PathElement`: `path_type` (u8), `fill_color`, `stroke_color`, `line_width`, `line_cap`, `line_join`, `points` (флат-список), `commands` (список строк), `bbox`.
  - `ImageElement`: `image_data` (bytes), `width`, `height`, `color_space`, `matrix`, `bbox`.
- **Демо-скрипты** (`demo/demo_elements.py`, `demo/demo_pythonic_api.py`) печатают данные элементов в консоль, но не визуализируют.
- **API-спека** содержит эскиз matplotlib-визуализации (строки 175–202) — отправная точка.

### Отсутствует

- Python-модуль визуализации (все отрисовки — вручную в демо).
- Интерактивный просмотр страниц (листание).
- Консольный вывод текста параллельно с графической отрисовкой.
- Зависимость `matplotlib` (и `Pillow` для декодирования изображений) не объявлена в `pyproject.toml`.

---

## Выход

- **Python-модуль `pager_pdf_parser/visualization/`** — чистый Python, функции отрисовки элементов на matplotlib Axes.
- **`render_page(page, ax)`** — отрисовка всех элементов страницы (текст, пути, изображения) на переданном Axes.
- **`render_document(doc)`** — интерактивный просмотрщик с листанием страниц (стрелки влево/вправо).
- **`print_page_text(page)`** — вывод текстовых элементов страницы в консоль в порядке извлечения.
- **Демо-скрипт `demo/demo_render.py`** — CLI-утилита: загружает PDF, открывает интерактивный просмотрщик.
- **Опциональная зависимость `[viz]`** в `pyproject.toml`: `matplotlib`, `Pillow`.
- **Тесты `tests/test_visualization.py`** — smoke-тесты отрисовки с неинтерактивным backend (Agg).

---

## Критерии приёмки

1. **`python -c "from pager_pdf_parser.visualization import render_page, render_document, print_page_text; print('OK')"`** — импорт без ошибок (даже без matplotlib, с ленивым импортом).
2. **`maturin develop && python demo/demo_render.py tests/fixtures/simple.pdf`** — открывается окно с первой страницей, клавиши ←/→ листают страницы, текст элементов выводится в консоль.
3. **Текстовые элементы** отрисовываются на корректных позициях (используется `TextElement.position`), с правильным шрифтом, размером и цветом.
4. **Путевые элементы** отрисовываются через `matplotlib.patches.PathPatch`: заливка (`facecolor`) для FILL/FILL_STROKE, обводка (`edgecolor`, `linewidth`) для STROKE/FILL_STROKE. CLIP и NoOp не отрисовываются (или отрисовываются серым пунктиром как отладочная опция).
5. **Изображения** отрисовываются через `ax.imshow()` с позиционированием по `bbox`, с Pillow-декодированием `image_data`.
6. **Консольный вывод**: при листании страницы в консоль печатается `[Page N]` и список текстовых элементов с их содержимым.
7. **Листание**: клавиши `←`/`→` и `h`/`l` переключают страницы; `q`/`Esc` закрывает окно. Заголовок окна показывает `PDF: {filename} — Page {n}/{total}`.
8. **Неинтерактивный режим**: `render_page(page, ax)` работает без создания окна — можно сохранить в файл (`plt.savefig`).
9. **`pytest tests/test_visualization.py -v`** — все smoke-тесты проходят (backend Agg, не открывают окон).
10. **Без matplotlib библиотека импортируется:** `import pager_pdf_parser` не требует matplotlib (визуализация — опциональный подмодуль).

---

## Задачи

### Задача 1: Модуль визуализации `pager_pdf_parser/visualization/`

**Исполнитель:** coder
**Приоритет:** high
**Файлы:**
- `python/pager_pdf_parser/visualization/__init__.py` (новый)
- `python/pager_pdf_parser/__init__.py` (добавить ре-экспорт `visualization`)

**Описание:**

Создать чистый Python-модуль с функциями отрисовки элементов PDF на matplotlib Axes. Модуль использует ленивый импорт matplotlib/Pillow — при отсутствии зависимостей выбрасывается `ImportError` с понятным сообщением.

#### 1a. Координатная система

PDF использует систему координат с началом в левом нижнем углу (bottom-left origin). Matplotlib по умолчанию тоже использует bottom-left origin. **Переворота Y-координат не требуется** — позиции элементов используются как есть. Оси настраиваются на `page.media_box` (или `page.crop_box`, если он меньше media_box).

```python
ax.set_xlim(page.media_box[0], page.media_box[2])
ax.set_ylim(page.media_box[1], page.media_box[3])
ax.set_aspect('equal')
```

Для отрисовки изображений через `imshow` используется параметр `extent` с bbox элемента и `origin='upper'` (изображения хранятся верхней строкой первой).

#### 1b. `render_page(page, ax=None, show_bboxes=False, show_clip_paths=False) -> Axes`

Отрисовывает все элементы страницы. Если `ax is None`, создаёт новую фигуру. Устанавливает границы осей по `media_box`. Вызывает `render_element` для каждого элемента. Возвращает `ax`.

#### 1c. `render_element(elem, ax, page_height, *, show_clip_paths=False)`

Диспетчер: по `element_type` вызывает `_render_text`, `_render_path` или `_render_image`.

#### 1d. `_render_text(elem, ax, page_height)`

```python
x, y = elem.position
ax.text(x, y, elem.text,
    fontsize=elem.font_size * 0.75,
    color=elem.color,
    fontfamily='monospace',
    clip_on=True,
    verticalalignment='baseline')
```

Коэффициент 0.75 — эмпирическая эвристика для перевода PDF-единиц в пункты шрифта.

#### 1e. `_render_path(elem, ax, *, show_clip_paths=False)`

Строит matplotlib Path из `commands` + `points`:
- `"M"` → 1 точка, `Path.MOVETO`
- `"L"` → 1 точка, `Path.LINETO`
- `"C"` → 3 точки, `Path.CURVE4` × 3
- `"Z"` → 0 точек, `Path.CLOSEPOLY`
- `"R"` → пропустить с warning или обработать как rectangle

Цвета по `path_type`:
- FILL (1): `facecolor=elem.fill_color`, `edgecolor='none'`
- STROKE (2): `facecolor='none'`, `edgecolor=elem.stroke_color`, `linewidth=elem.line_width`
- FILL_STROKE (3): `facecolor=elem.fill_color`, `edgecolor=elem.stroke_color`, `linewidth=elem.line_width`
- CLIP (4): при `show_clip_paths=True` — серый пунктир; иначе пропустить
- NoOp (5): пропустить

Создаёт `matplotlib.path.Path(vertices, codes)` → `patches.PathPatch` → `ax.add_patch()`.

#### 1f. `_render_image(elem, ax)`

```python
from PIL import Image as PILImage
from io import BytesIO

img = PILImage.open(BytesIO(elem.image_data))
x0, y0, x1, y1 = elem.bbox
if img.mode not in ('RGB', 'RGBA'):
    img = img.convert('RGB')
ax.imshow(img, extent=(x0, x1, y0, y1), origin='upper', aspect='auto', zorder=0)
```

#### 1g. `print_page_text(page, file=None)`

Выводит текстовые элементы в консоль в формате:
```
  [F1, 12.0pt] "Hello World"
```

#### 1h. `render_document(doc, start_page=0)`

Интерактивный просмотрщик. Управление: ←/h — назад, →/l — вперёд, q/Esc — выход. При смене страницы: `ax.clear()`, `render_page(doc[current_page], ax)`, `print_page_text(...)`, обновление canvas.

**Критерии:**
- Все функции реализованы в одном файле `__init__.py`.
- Ленивый импорт: `import pager_pdf_parser.visualization` не требует matplotlib.
- `render_page` работает без аргумента `ax` (создаёт фигуру).
- `render_document` корректно переключает страницы и обновляет заголовок.

---

### Задача 2: Демо-скрипт `demo/demo_render.py`

**Исполнитель:** coder
**Приоритет:** high
**Файлы:**
- `demo/demo_render.py` (новый)

**Описание:**

```python
#!/usr/bin/env python3
"""Interactive PDF page viewer using matplotlib.

Usage:
    python demo/demo_render.py [path/to/file.pdf]

If no path is given, defaults to tests/fixtures/simple.pdf.
"""

import sys
from pager_pdf_parser import parse
from pager_pdf_parser.visualization import render_document


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"
    print(f"Loading: {path}")
    doc = parse(path)
    print(f"Document: {doc.header}, pages: {doc.num_pages}")
    render_document(doc)


if __name__ == "__main__":
    main()
```

**Критерии:**
- `python demo/demo_render.py` открывает simple.pdf.
- При невалидном PDF — `PDFParseError`.
- При отсутствии matplotlib — `ImportError` с указанием `pip install pager-pdf-parser[viz]`.

---

### Задача 3: Опциональные зависимости `[viz]` в pyproject.toml

**Исполнитель:** coder
**Приоритет:** medium
**Файлы:**
- `pyproject.toml` (изменить)

**Описание:**

Добавить секцию:
```toml
[project.optional-dependencies]
viz = [
    "matplotlib>=3.5",
    "Pillow>=9.0",
]
```

**Критерии:**
- `pip install -e ".[viz]"` устанавливает matplotlib и Pillow.
- `pip install -e .` не тянет matplotlib.

---

### Задача 4: Тесты визуализации `tests/test_visualization.py`

**Исполнитель:** coder
**Приоритет:** medium
**Файлы:**
- `tests/test_visualization.py` (новый)

**Описание:**

Smoke-тесты с `matplotlib.use('Agg')`. Минимум 8 тестов:

| # | Тест | Описание |
|---|------|----------|
| 1 | `test_render_page_creates_axes(doc)` | `render_page(doc[0])` возвращает Axes |
| 2 | `test_render_page_all_pages(doc)` | Все страницы рендерятся без ошибок |
| 3 | `test_render_element_text(page)` | `render_element` для текста без ошибок |
| 4 | `test_render_element_path(page)` | `render_element` для путей без ошибок |
| 5 | `test_render_element_image(page)` | `render_element` для изображений без ошибок |
| 6 | `test_render_page_with_bboxes(page)` | `show_bboxes=True` без ошибок |
| 7 | `test_print_page_text(page)` | Вывод текста через `io.StringIO` |
| 8 | `test_render_element_dispatch(page)` | Все элементы страницы рендерятся |

**Критерии:**
- `pytest tests/test_visualization.py -v` — все тесты проходят.
- Не открывают окон (backend Agg).

---

### Задача 5: Документация потока визуализации

**Исполнитель:** documenter
**Приоритет:** low
**Файлы:**
- `docs/project/flows/visualization-flow.md` (новый)

**Описание:**

Документировать поток данных от PDF до matplotlib с разделами:
1. Обзор потока (ASCII-диаграмма)
2. Координатные системы (bottom-left origin)
3. Отрисовка текста (эвристика font_size * 0.75)
4. Отрисовка путей (соответствие команд PDF кодам mpl Path)
5. Отрисовка изображений (Pillow + extent)
6. Интерактивный просмотрщик
7. Ограничения (NoOp, clipping, CMYK, etc.)

---

## Волны исполнения

### Wave 1 — Ядро визуализации

| Задача | Файлы | Описание |
|--------|-------|----------|
| **1** | `python/pager_pdf_parser/visualization/__init__.py`, `python/pager_pdf_parser/__init__.py` | Модуль визуализации: `render_page`, `render_element`, `render_document`, `print_page_text` |

### Wave 2 — Демо, зависимости, тесты, документация (параллельно)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **2** | `demo/demo_render.py` | CLI-демо с интерактивным просмотрщиком |
| **3** | `pyproject.toml` | Опциональная зависимость `[viz]` |
| **4** | `tests/test_visualization.py` | Smoke-тесты с backend Agg |
| **5** | `docs/project/flows/visualization-flow.md` | Документация потока визуализации |

---

## Риски

| Риск | Вероятность | Влияние | Смягчение |
|------|-------------|---------|-----------|
| `TextElement.position` вычисляется относительно CTM, а не media_box — текст может смещаться | Medium | Medium | Проверить на simple.pdf; при необходимости нормализовать относительно media_box |
| Pillow не декодирует JPEG2000/JPXDecode — изображения пропадают | Medium | Low | Ловить исключение, выводить warning, пропускать |
| Команда `"R"` в PathElement.commands — неизвестное потребление точек | Low | Medium | Исследовать на реальных PDF; обработать или пропустить |
| `font_size * 0.75` — неточная эвристика | Medium | Low | Документировать как эвристику, добавить параметр `font_scale` |
| `plt.show()` блокирует — клавиатурные события не работают в некоторых backend | Low | Medium | Использовать `fig.canvas.mpl_connect` до `plt.show()` |
| CMYK-изображения с искажением цвета | Medium | Low | Конвертировать через Pillow, документировать как best-effort |

---

## Ограничения текущего этапа (out of scope)

- **Точный матчинг шрифтов** — `font_size * 0.75` эвристика. Метрики глифов — на Этап 06.
- **Clipping paths** — `W`/`W*` не отслеживаются экстрактором. Все пути без clipping.
- **Прозрачность (Blend modes, Opacity)** — `gs` с `/CA`/`/ca`/`/BM` не обрабатывается.
- **Form XObjects** — `Do` с Form XObject не раскрывается.
- **Inline images** — `BI`/`ID`/`EI` не парсятся.
- **Shading (градиенты)** — `sh` не обрабатывается.
- **DeviceN, Separation, ICCBased** — не конвертируются в RGB.
- **Annotations, формы, мультимедиа** — не извлекаются.
- **Сохранение viewport между страницами** — каждая страница с дефолтными границами.
- **Сравнение с оригиналом** — нет side-by-side с растеризованным PDF.

---

## Примечания

- **Ленивый импорт matplotlib/Pillow** — ключевое требование. Фактический импорт внутри функций при первом вызове.
- **Коэффициент `0.75` для font_size** — эмпирический для стандартных 14 шрифтов PDF. Уточнение — Этап 06.
- **Порядок отрисовки** — изображения (zorder=0), пути, текст. Соответствует типичному PDF, но не гарантирует корректный z-order.
- **`render_document()` не сохраняет zoom/pan** — оси пересоздаются при смене страницы.
- **Команда `"R"` в PathElement.commands** — если встречается, потребляет 1 точку (угол). Уточнить при реализации.
- **NoOp-пути** (`path_type == 5`) — невидимы, не отрисовываются.
