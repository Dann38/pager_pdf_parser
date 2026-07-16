# API-спека: Pager PDF Parser (Python-интерфейс)

**Версия:** 1.0
**Дата:** 2026-07-16
**Связанные документы:** `docs/project/models/pdf-document.md`, ADR-00001

---

## Обзор

Библиотека предоставляет Python-интерфейс к нативному PDF-парсеру (Rust через PyO3).

- **Пакет:** `pager_pdf_parser`
- **Главный класс:** `Document`

---

## Эндпоинты (публичные классы/функции)

### `pager_pdf_parser.parse(filepath: str | Path | bytes) -> Document`

Парсит PDF из файла или байтового буфера.

**Параметры:**
- `filepath: str | Path | bytes` — путь к файлу или байтовый буфер

**Возвращает:**
- `Document` — распарсенный документ

**Исключения:**
- `PDFParseError` — файл не является валидным PDF
- `FileNotFoundError` — файл не найден

---

### `class Document`

Представляет PDF-документ.

**Свойства:**
| Свойство | Тип | Описание |
|----------|-----|----------|
| `header` | `PDFVersion` | Версия PDF (`%PDF-1.7`) |
| `pages` | `list[Page]` | Список страниц (ленивая загрузка) |
| `num_pages` | `int` | Общее количество страниц |
| `trailer` | `dict` | Trailer dictionary |
| `metadata` | `dict | None` | Метаданные документа (из Info dict / XMP) |
| `is_encrypted` | `bool` | Зашифрован ли документ |

**Методы:**

#### `Document.get_object(id: int, generation: int = 0) -> Any`
Получить косвенный объект по номеру.

#### `Document.__getitem__(page_num: int) -> Page`
Доступ к странице по номеру (0-based).

---

### `class Page`

Представляет одну страницу PDF.

**Свойства:**
| Свойство | Тип | Описание |
|----------|-----|----------|
| `number` | `int` | Номер страницы (1-based) |
| `media_box` | `tuple[float, float, float, float]` | Размер страницы (x0, y0, x1, y1) |
| `crop_box` | `tuple[float, float, float, float]` | Crop box |
| `rotation` | `int` | Поворот страницы (0/90/180/270) |
| `width` | `float` | Ширина страницы в пунктах |
| `height` | `float` | Высота страницы в пунктах |

**Методы:**

#### `Page.elements() -> list[PageElement]`
Извлечь все базовые элементы страницы (текст, пути, изображения).

#### `Page.text() -> list[TextElement]`
Извлечь только текстовые элементы.

#### `Page.paths() -> list[PathElement]`
Извлечь векторные элементы.

#### `Page.images() -> list[ImageElement]`
Извлечь изображения (с декодированными бинарными данными).

#### `Page.content_stream() -> ContentStream`
Получить сырой поток контента.

---

### `class PageElement` (базовый, не инстанцируется напрямую)

Поля, общие для всех элементов:

| Поле | Тип | Описание |
|------|-----|----------|
| `element_type` | `ElementType` | Тип элемента (TEXT, PATH, IMAGE) |
| `bbox` | `tuple[float, float, float, float]` | Границы элемента |
| `page` | `int` | Номер страницы |

---

### `class TextElement(PageElement)`

| Поле | Тип | Описание |
|------|-----|----------|
| `text` | `str` | Текстовое содержимое |
| `font_name` | `str` | Имя шрифта |
| `font_size` | `float` | Размер шрифта |
| `color` | `tuple[float, float, float]` | Цвет текста (RGB, 0-1) |
| `matrix` | `tuple[float, ...]` | 6 чисел матрицы трансформации |

---

### `class PathElement(PageElement)`

| Поле | Тип | Описание |
|------|-----|----------|
| `path_type` | `PathType` | FILL, STROKE, FILL_STROKE, CLIP |
| `color` | `tuple[float, float, float]` | Цвет заливки/обводки (RGB, 0-1) |
| `line_width` | `float` | Толщина линии |
| `points` | `list[tuple[float, float]]` | Точки пути |
| `commands` | `list[str]` | Команды пути (M, L, C, Z...) |

---

### `class ImageElement(PageElement)`

| Поле | Тип | Описание |
|------|-----|----------|
| `image_data` | `bytes` | Декодированные данные изображения (PNG) |
| `width` | `int` | Ширина в пикселях |
| `height` | `int` | Высота в пикселях |
| `color_space` | `str` | Цветовое пространство |
| `matrix` | `tuple[float, ...]` | Матрица трансформации |

---

### `class ContentStream`

| Свойство | Тип | Описание |
|----------|-----|----------|
| `raw` | `bytes` | Сырые данные потока |
| `operations` | `list[Operation]` | Распарсенные операции (ленивая загрузка) |
| `length` | `int` | Размер данных в байтах |

### `class Operation`

| Поле | Тип | Описание |
|------|-----|----------|
| `operator` | `str` | Имя оператора (Tj, BT, cm, q, etc.) |
| `operands` | `list` | Операнды операции |

---

## Перечисления

### `ElementType`
- `ElementType.TEXT`
- `ElementType.PATH`
- `ElementType.IMAGE`

### `PathType`
- `PathType.FILL`
- `PathType.STROKE`
- `PathType.FILL_STROKE`
- `PathType.CLIP`

---

## Использование с matplotlib (пример целевого сценария)

```python
import matplotlib.pyplot as plt
import matplotlib.patches as patches
from pager_pdf_parser import parse, ElementType, PathType

doc = parse("document.pdf")
page = doc.pages[0]

fig, ax = plt.subplots(figsize=(page.width/72, page.height/72))

for elem in page.elements():
    if elem.element_type == ElementType.TEXT:
        # Отрисовка текста
        x, y = elem.matrix[4], elem.matrix[5]
        ax.text(x, page.height - y, elem.text,
                fontsize=elem.font_size * 0.75,
                color=elem.color)

    elif elem.element_type == ElementType.PATH:
        # Отрисовка путей
        path = patches.PathPatch(...)
        ax.add_patch(path)

    elif elem.element_type == ElementType.IMAGE:
        # Отрисовка изображений
        ax.imshow(...)

plt.show()
```
