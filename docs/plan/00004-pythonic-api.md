# Этап 04: Pythonic API — рефакторинг биндингов, иерархия классов, исключения, enums

**Статус:** ⚪ запланировано  
**Дата создания:** 2026-07-16  
**Зависимости:** Этап 02 (базовый парсинг), Этап 03 (извлечение элементов)  
**Связанные документы:**
- [API-спека: Python-интерфейс](../project/api/parser-api.md)
- [Модель данных: PDF Document](../project/models/pdf-document.md)
- [Архитектура проекта](../project/architecture.md)
- [Глобальный план](global.md)
- [Этап 03: Извлечение элементов](00003-element-extraction.md)

---

## Вход

- `python/src/lib.rs` (533 строки) — существующие PyO3-биндинги v0.1.0: `PyDocument`, `PyPage`, `PyPageElement` (tagged union), `PyTextElement`, `PyPathElement`, `PyImageElement`.
- `pdf_core` crate полностью реализован: `Document`, `Page`, `PageElement`, `PathType`, `ContentStream`, токенизатор, экстрактор.
- `python/pager_pdf_parser/` — пустая директория Python-пакета (нет `__init__.py`).
- Существующие демо-скрипты используют старый API: `Document.parse(path)`, `page.elements()`, обращаются к `ctm` на ImageElement, проверяют `element_type == 1` как `int`.

### Текущие недостатки биндингов

| Проблема | Текущее поведение | Целевое поведение |
|----------|-------------------|-------------------|
| Не-Pythonic-имена | `PyDocument.version`, `PyImageElement.ctm` | `Document.header`, `ImageElement.matrix` |
| Метод вместо свойства | `doc.pages()` — метод | `doc.pages` — `#[getter]` |
| Метод вместо `dunder` | Нет `__getitem__` | `Document.__getitem__` → `doc[0]` |
| `Document.parse` — static method | `Document.parse(path)` | `parse(filepath)` — отдельная функция |
| Отсутствует кастомное исключение | `PyValueError`, `PyIOError` | `PDFParseError` |
| Отсутствуют свойства | Нет `Document.is_encrypted`, `Page.crop_box`, `PageElement.page` | Добавить |
| Плоский tagged union | `PyPageElement` с 16 `Option`-полями | Иерархия `PageElement` → `TextElement`, `PathElement`, `ImageElement` |
| Int-константы вместо IntEnum | `ELEMENT_TYPE_TEXT = 1` | `ElementType.TEXT = 1` (Python IntEnum) |
| Нет `ContentStream` / `Operation` | `page.content_stream` возвращает `PyBytes` | `ContentStream` с `.raw`, `.operations`, `.length` |
| Нет Python-стороннего `__init__.py` | Пустая директория | `__init__.py` с `ElementType`, `PathType`, `parse()`, ре-экспортами |
| Монолитный `lib.rs` | Весь код в одном файле (533 строки) | Модульная структура: `error.rs`, `content_stream.rs`, `elements.rs`, `document.rs`, `page.rs`, `conversion.rs`, `lib.rs` |

---

## Выход

- Модульная структура Python-биндингов: 7 файлов Rust + `__init__.py` на Python-стороне.
- Иерархия классов через PyO3 `extends`: `PageElement` (базовый) → `TextElement`, `PathElement`, `ImageElement`.
- Python `IntEnum`: `ElementType` (TEXT=1, PATH=2, IMAGE=3), `PathType` (FILL=1, STROKE=2, FILL_STROKE=3, CLIP=4).
- Кастомное исключение `PDFParseError` (наследуется от `Exception`).
- Top-level функция `parse(filepath: str | Path | bytes) -> Document`.
- `Document.pages` как свойство-геттер, `Document.__getitem__`, `Document.is_encrypted`, `Document.header`.
- `Page.crop_box`, `PageElement.page` (номер страницы).
- `ContentStream` и `Operation` классы, доступные через `Page.content_stream()`.
- Переименование: `ImageElement.ctm` → `matrix`.
- Python-пакет с чистым публичным API через `__init__.py`.
- Обновлённые демо-скрипты + новый `demo/demo_pythonic_api.py`.
- Python unit-тесты на новый API.

---

## Критерии приёмки

1. **Все импорты работают:** `python -c "from pager_pdf_parser import parse, ElementType, PathType, PDFParseError, Document, Page, PageElement, TextElement, PathElement, ImageElement, ContentStream, Operation; print('OK')"` — без ошибок.
2. **Иерархия наследования:** `isinstance(page.text()[0], PageElement)` → `True`.
3. **IntEnum сравнение:** `page.text()[0].element_type == ElementType.TEXT` → `True`.
4. **`Document.pages` — свойство:** `doc.pages` возвращает `list[Page]` (не вызывается как метод, хотя старый `pages()` метод может быть оставлен deprecated).
5. **`Document.__getitem__`:** `doc[0]` возвращает `Page`.
6. **`parse()` из bytes:** `parse(b"%PDF-1.4\n...")` → `Document`.
7. **`parse()` из pathlib.Path:** `parse(Path("file.pdf"))` → `Document`.
8. **`PDFParseError`:** `parse("nonexistent.pdf")` → `FileNotFoundError`; `parse(b"not a pdf")` → `PDFParseError`.
9. **`ContentStream`:** `page.content_stream()` возвращает `ContentStream` с `.raw` (bytes), `.operations` (list[Operation]), `.length` (int); `op.operator` (str), `op.operands` (list).
10. **`ImageElement.matrix`:** атрибут называется `matrix`, а не `ctm`; возвращает 6-tuple float.
11. **Демо работает:** `maturin develop && python demo/demo_pythonic_api.py tests/fixtures/simple.pdf` — выполняется без ошибок.
12. **Тесты проходят:** `cargo test -p python` — все Rust-тесты проходят.
13. **Обратная совместимость:** существующие демо (`demo_hello.py`, `demo_parser.py`, `demo_elements.py`) продолжают работать без изменений или с минимальными изменениями (обновить импорты).

---

## Задачи

### Задача 1: `PDFParseError` + `ContentStream` + `Operation` (фундаментальные типы)

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `python/src/error.rs` (новый)
- `python/src/content_stream.rs` (новый)
- `python/src/lib.rs` (зарегистрировать новые классы в `#[pymodule]`)

**Описание:**

Создать два новых модуля для независимых типов, которые не зависят от иерархии элементов.

#### 1a. `python/src/error.rs` — `PDFParseError`

```rust
use pyo3::prelude::*;
use pyo3::create_exception;

create_exception!(pager_pdf_parser, PDFParseError, pyo3::exceptions::PyException);
```

`PDFParseError` — кастомное исключение Python, наследуется от `PyException`. Используется во всех функциях парсинга (`parse()`, `Document.__init__` через `parse()`) для ошибок формата PDF. Ошибки ввода-вывода (файл не найден) должны пробрасываться как `FileNotFoundError` (стандартное исключение Python), а не `PDFParseError`.

**Критерии:**
- `PDFParseError` виден как `pager_pdf_parser.PDFParseError`.
- `parse(b"garbage")` → `PDFParseError`.
- `parse("/nonexistent/file.pdf")` → `FileNotFoundError` (не `PDFParseError`).

#### 1b. `python/src/content_stream.rs` — `PyContentStream` и `PyOperation`

```rust
#[pyclass(name = "ContentStream")]
struct PyContentStream {
    raw: Vec<u8>,
    operations: Vec<PyOperation>,  // распарсены eagerly, не lazy (см. out of scope)
}

#[pymethods]
impl PyContentStream {
    #[getter]
    fn raw(&self, py: Python<'_>) -> Py<PyBytes> { ... }

    #[getter]
    fn operations(&self) -> Vec<&PyOperation> { ... } // или Vec<PyOperation>

    #[getter]
    fn length(&self) -> usize { self.raw.len() }
}

#[pyclass(name = "Operation")]
struct PyOperation {
    #[pyo3(get)]
    operator: String,
    #[pyo3(get)]
    operands: Vec<String>,  // операнды как строки (упрощение: числа → str, имена → str, строки → str)
}
```

Токенизация выполняется в конструкторе `PyContentStream::new(raw: Vec<u8>)` через вызов `pdf_core::elements::operations::tokenize()`. Операнды конвертируются в строки для передачи в Python (числа через `Display`, имена с префиксом `/`, строки с `()`).

**Критерии:**
- `cs = page.content_stream()` → `ContentStream`.
- `cs.raw` → `bytes`.
- `cs.length` → `int`.
- `cs.operations` → `list[Operation]`.
- `cs.operations[0].operator` → `str` (например, `"BT"`, `"Tf"`, `"Tj"`).
- `cs.operations[0].operands` → `list[str]` (например, `["/F1", "12"]`).
- Пустой content stream → `ContentStream { raw: b"", operations: [], length: 0 }`.

#### Регистрация в `lib.rs`

Добавить в `#[pymodule]`:
```rust
m.add_class::<PyContentStream>()?;
m.add_class::<PyOperation>()?;
m.add("PDFParseError", py.get_type::<PyPDFParseError>())?;
```

---

### Задача 2: Python-side enums + `__init__.py`

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `python/pager_pdf_parser/__init__.py` (заполнить)

**Описание:**

Создать `__init__.py` на Python-стороне. IntEnum-ы определяются на чистом Python (не в PyO3), что проще и позволяет использовать все возможности Python enum (сравнение, итерация, `auto()`). Публичный API должен ре-экспортировать все нужные имена из нативного модуля.

```python
"""Pager PDF Parser — низкоуровневая библиотека для извлечения базовых элементов PDF."""
from enum import IntEnum

# ── Ре-экспорт из нативного Rust-модуля ────────────────────────────────────
from pager_pdf_parser._core import (
    Document,
    Page,
    PageElement,
    TextElement,
    PathElement,
    ImageElement,
    ContentStream,
    Operation,
    PDFParseError,
    __version__,
)

# ── IntEnum-ы (чистый Python) ──────────────────────────────────────────────

class ElementType(IntEnum):
    TEXT  = 1
    PATH  = 2
    IMAGE = 3


class PathType(IntEnum):
    FILL        = 1
    STROKE      = 2
    FILL_STROKE = 3
    CLIP        = 4
```

**Важно:** нативный модуль будет переименован в `_core` (через `#[pymodule] name = "_core"` в `lib.rs` — нужно согласовать это на этапе задачи 3). Альтернатива: оставить имя `pager_pdf_parser` для нативного модуля, а Python-пакет `pager_pdf_parser` ре-экспортировать через `__init__.py` (требует настройки maturin `python-source = "python"` или `module-name`).

**Техническое решение (план):** Переименовать нативный модуль в `_core`:
- `#[pymodule]` → `#[pymodule(name = "_core")]`
- В `Cargo.toml` крейта `python`: `[lib] name = "_core"`
- В `pyproject.toml` maturin: `module-name = "pager_pdf_parser._core"`
- `__init__.py` импортирует из `pager_pdf_parser._core` и ре-экспортирует.

Если такое переименование ломает maturin-сборку, альтернативный fallback: оставить имя `pager_pdf_parser`, а `ElementType`/`PathType` и `parse()` располагать в `__init__.py`, импортируя типы из нативного модуля.

**Критерии:**
- `from pager_pdf_parser import ElementType; ElementType.TEXT == 1` → `True`.
- `from pager_pdf_parser import PathType; PathType.FILL == 1` → `True`.
- `isinstance(ElementType.TEXT, int)` → `True` (IntEnum).
- `ElementType(1) is ElementType.TEXT` → `True`.

---

### Задача 3: Разбиение `lib.rs` на модули

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `python/src/lib.rs` (сократить до `#[pymodule]` + `parse()`)
- `python/src/document.rs` (выделить из `lib.rs`)
- `python/src/page.rs` (выделить из `lib.rs`)
- `python/src/conversion.rs` (выделить из `lib.rs`)
- `python/src/elements.rs` (пока перенести существующий код, переписан в задаче 4)

**Описание:**

Разделить монолитный `python/src/lib.rs` (533 строки) на модули. Перенос существующего кода без изменения логики — чистый рефакторинг. После разделения `lib.rs` содержит только:

```rust
mod conversion;
mod content_stream;
mod document;
mod elements;
mod error;
mod page;

use pyo3::prelude::*;

#[pymodule]
fn pager_pdf_parser(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // регистрация всех классов
    // регистрация констант (временно; будут удалены в задаче 4)
    // PDFParseError
    m.add("__version__", "0.1.0")?;
    Ok(())
}
```

#### Распределение по модулям:

| Модуль | Содержимое |
|--------|-----------|
| `document.rs` | `PyDocument`: `parse()` (пока static method), `num_pages`, `version`, `pages()`, `trailer()`, `metadata()`, `get_object()` |
| `page.rs` | `PyPage`: `number`, `media_box`, `rotation`, `width`, `height`, `elements()`, `text()`, `paths()`, `images()`, `content_stream()` |
| `elements.rs` | `PyPageElement`, `PyTextElement`, `PyPathElement`, `PyImageElement`, их `From<PageElement>` реализации |
| `conversion.rs` | `primitive_to_py()`, `path_type_to_u8()` |
| `error.rs` | `PDFParseError` (из задачи 1) |
| `content_stream.rs` | `PyContentStream`, `PyOperation` (из задачи 1) |
| `lib.rs` | `#[pymodule]`, `mod`-объявления, `parse()` (добавляется в задаче 5) |

**Критерии:**
- `maturin develop` — сборка проходит.
- `python -c "from pager_pdf_parser import Document; d = Document.parse('tests/fixtures/simple.pdf'); print(d.num_pages)"` — работает как до рефакторинга.
- Все существующие демо-скрипты работают.
- Каждый модуль содержит только свою зону ответственности.

---

### Задача 4: Иерархия `PageElement` → `TextElement` / `PathElement` / `ImageElement`

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `python/src/elements.rs` (переписать)
- `python/src/conversion.rs` (обновить — могут измениться хелперы)
- `python/src/page.rs` (обновить — `elements()` возвращает новую иерархию)
- `python/src/lib.rs` (обновить регистрацию классов)

**Описание:**

Переписать `PyPageElement` с tagged-union на базовый класс с `#[pyclass(subclass)]` и конкретные подклассы с `#[pyclass(extends = PyPageElement)]`.

#### Модель классов:

```rust
// Базовый класс
#[pyclass(name = "PageElement", subclass)]
struct PyPageElement {
    #[pyo3(get)]
    element_type: u8,    // 1=TEXT, 2=PATH, 3=IMAGE
    #[pyo3(get)]
    bbox: (f64, f64, f64, f64),
    #[pyo3(get)]
    page: u32,           // НОВОЕ: номер страницы
}

// Подклассы
#[pyclass(name = "TextElement", extends = PyPageElement)]
struct PyTextElement {
    #[pyo3(get)]
    text: String,
    #[pyo3(get)]
    font_name: Option<String>,
    #[pyo3(get)]
    font_size: f64,
    #[pyo3(get)]
    color: (f64, f64, f64),
    #[pyo3(get)]
    position: (f64, f64),
    #[pyo3(get)]
    matrix: (f64, f64, f64, f64, f64, f64),
}

#[pyclass(name = "PathElement", extends = PyPageElement)]
struct PyPathElement {
    #[pyo3(get)]
    path_type: u8,         // 1=FILL, 2=STROKE, 3=FILL_STROKE, 4=CLIP
    #[pyo3(get)]
    fill_color: (f64, f64, f64),
    #[pyo3(get)]
    stroke_color: (f64, f64, f64),
    #[pyo3(get)]
    line_width: f64,
    #[pyo3(get)]
    points: Vec<(f64, f64)>,
    #[pyo3(get)]
    commands: Vec<String>,
}

#[pyclass(name = "ImageElement", extends = PyPageElement)]
struct PyImageElement {
    #[pyo3(get)]
    image_data: Vec<u8>,
    #[pyo3(get)]
    width: u32,
    #[pyo3(get)]
    height: u32,
    #[pyo3(get)]
    color_space: String,
    #[pyo3(get)]
    matrix: (f64, f64, f64, f64, f64, f64),  // переименовано: было ctm
}
```

#### Конструирование через `PyClassInitializer`:

```rust
fn from_text_element(t: TextElement, page_num: u32) -> PyClassInitializer<PyTextElement> {
    let base = PyPageElement {
        element_type: 1,
        bbox: t.bbox,
        page: page_num,
    };
    let child = PyTextElement {
        text: t.text,
        font_name: t.font_name,
        font_size: t.font_size,
        color: t.color,
        position: t.position,
        matrix: (t.matrix[0], t.matrix[1], t.matrix[2], t.matrix[3], t.matrix[4], t.matrix[5]),
    };
    PyClassInitializer::new(base).add_subclass(child)
}
```

#### Изменения в `PyPage`:

Методы `elements()` / `text()` / `paths()` / `images()` должны возвращать конкретные типы:
- `elements()` → `Vec<Py<PyPageElement>>` (разные подклассы, обёрнутые в `Py`)
- `text()` → `Vec<PyTextElement>`
- `paths()` → `Vec<PyPathElement>`
- `images()` → `Vec<PyImageElement>`

Каждый элемент создаётся через `PyClassInitializer` и `.into_py(py)`.

#### Конвертация `u8` → Python IntEnum:

Видимые Python-пользователю `element_type` и `path_type` остаются `u8`, но Python-side `ElementType` и `PathType` IntEnum-ы (из задачи 2) имеют те же числовые значения, что и старые константы. Это обеспечивает совместимость:
- Старый код с `element_type == 1` — работает.
- Новый код с `element_type == ElementType.TEXT` — работает (IntEnum.__eq__ сравнивает по значению).
- `ElementType(page.elements()[0].element_type)` — работает.

**Критерии:**
- `isinstance(page.text()[0], PageElement)` → `True`.
- `page.text()[0].element_type` → `1` (int) и `ElementType.TEXT` → равенство `True`.
- `image_element.matrix` → 6-tuple float (атрибут называется `matrix`, не `ctm`).
- `page.elements()` возвращает элементы с правильным типом (TextElement, PathElement, ImageElement).
- `page.text()[0].page` → `1` (номер страницы, 1-based).
- Нет паники при конструировании через `PyClassInitializer`.
- `maturin develop` — сборка успешна.
- Пользователь может написать `if elem.element_type == ElementType.TEXT`.

---

### Задача 5: `parse()`, `Document`/`Page` enhancements

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `python/src/lib.rs` (добавить `#[pyfunction] fn parse`)
- `python/src/document.rs` (добавить `header`, `is_encrypted`, `__getitem__`, `pages` как getter, deprecated `pages()`)
- `python/src/page.rs` (добавить `crop_box` getter)

**Описание:**

#### 5a. Top-level `parse()` функция

```rust
#[pyfunction]
fn parse(filepath: &Bound<'_, PyAny>) -> PyResult<Py<PyDocument>> {
    // Проверить тип аргумента через isinstance:
    // - str / Path → открыть файл, прочитать, parse
    // - bytes → parse напрямую
    // - иначе → TypeError
}
```

Логика проверки типа:
1. Импортировать `pathlib.Path` через `py.import("pathlib")?.getattr("Path")?`.
2. `filepath.is_instance(pathlib_type)?` → `Path`, преобразовать в `str` через `str()`.
3. `filepath.is_instance_of::<PyString>()?` → `str`, открыть файл.
4. `filepath.is_instance_of::<PyBytes>()?` → `bytes`, парсить напрямую.
5. Иначе → `PyTypeError::new_err("expected str, Path, or bytes")`.

При ошибке парсинга → `PDFParseError`.
При ошибке чтения файла → `FileNotFoundError` (пробросить из `fs::read`).

#### 5b. `Document.pages` как `#[getter]`

Добавить геттер `pages` рядом с существующим методом `pages()`:

```rust
#[getter]
fn pages(&self) -> Vec<PyPage> { ... }  // та же логика что и в pages()

fn pages_method(&self) -> Vec<PyPage> { ... }  // deprecated: выводит предупреждение
```

**Решение по обратной совместимости:** PyO3 позволяет иметь и getter `pages`, и метод `pages()` одновременно, но это конфликтует. Прагматичное решение: **getter `pages` + переименовать метод в `_pages()` (deprecated)**. Либо убрать старый `pages()` полностью, если пользователь согласен на breaking change. Альтернатива: оставить только getter `pages` и обновить демо-скрипты.

**Принятое решение для плана:** заменить метод `pages()` на getter `pages`, обновить все демо и тесты. Это breaking change этапа 04, осознанный — API приводится к Pythonic-виду.

#### 5c. `Document.__getitem__`

```rust
fn __getitem__(&self, index: usize) -> PyPage {
    let pages = self.inner.pages();
    let p = pages.get(index)
        .ok_or_else(|| PyIndexError::new_err("page index out of range"))?;
    // сконструировать PyPage
}
```

#### 5d. `Document.header`

Переименовать `version` в `header` (или добавить alias):

```rust
#[getter]
fn header(&self) -> String {
    self.inner.version()
}

// deprecated alias для обратной совместимости
#[getter]
fn version(&self) -> String {
    self.header()
}
```

#### 5e. `Document.is_encrypted`

```rust
#[getter]
fn is_encrypted(&self) -> bool {
    self.inner.is_encrypted()
}
```

Требует метод `Document::is_encrypted() -> bool` в `pdf_core`. Если метод отсутствует — добавить в `pdf_core/src/document.rs` (проверка наличия `/Encrypt` в trailer).

#### 5f. `Page.crop_box`

```rust
#[getter]
fn crop_box(&self) -> (f64, f64, f64, f64) {
    let pages = self.doc.pages();
    let page = pages.get(self.page_index).unwrap();
    let cb = page.crop_box();
    (cb.x0, cb.y0, cb.x1, cb.y1)
}
```

Требует метод `crop_box()` на `pdf_core::Page`. Если отсутствует — добавить: читает `/CropBox` из page-словаря, fallback на `/MediaBox`.

**Критерии:**
- `parse("tests/fixtures/simple.pdf")` → `Document`.
- `parse(Path("tests/fixtures/simple.pdf"))` → `Document`.
- `parse(b"%PDF-1.4\n1 0 obj...")` → `Document`.
- `parse(b"not a pdf")` → `PDFParseError`.
- `parse("nonexistent")` → `FileNotFoundError`.
- `parse([1, 2, 3])` → `TypeError`.
- `doc.pages` → `list[Page]` (свойство, не вызывается).
- `doc[0]` → `Page`.
- `doc[100]` → `IndexError`.
- `doc.header` → `"PDF-1.4"`.
- `doc.is_encrypted` → `bool`.
- `page.crop_box` → 4-tuple float.
- Старый `doc.version` getter работает (deprecated alias).
- Все демо-скрипты обновлены и работают с `doc.pages` вместо `doc.pages()`.

---

### Задача 6: Обновление демо-скриптов + новый `demo/demo_pythonic_api.py`

**Исполнитель:** coder  
**Приоритет:** medium  
**Файлы:**
- `demo/demo_hello.py` (обновить при необходимости)
- `demo/demo_parser.py` (обновить: `doc.pages` вместо `doc.pages()`)
- `demo/demo_elements.py` (обновить: `doc.pages`, `ElementType.TEXT`, `img.matrix`)
- `demo/demo_pythonic_api.py` (новый)

**Описание:**

Обновить существующие демо-скрипты под новый API. Создать новый скрипт, демонстрирующий все Pythonic-фичи этапа 04.

#### `demo/demo_pythonic_api.py`:

```python
"""Demo: Pythonic API — parse(), enums, class hierarchy, ContentStream."""
import sys
from pathlib import Path
from pager_pdf_parser import (
    parse, ElementType, PathType, PDFParseError,
    PageElement, ContentStream, Operation,
)

def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"
    
    # ── parse() из str / Path / bytes ──────────────────────────────────
    doc = parse(path)  # str
    # doc_from_pathlib = parse(Path(path))  # Path
    # with open(path, "rb") as f:
    #     doc_from_bytes = parse(f.read())  # bytes
    
    print(f"Document: {doc.header}")
    print(f"Pages: {doc.num_pages}")
    print(f"Encrypted: {doc.is_encrypted}")
    
    # ── Document.__getitem__ и .pages ──────────────────────────────────
    page = doc[0]                          # __getitem__
    print(f"Page[0]: {page.number}")
    print(f"  crop_box: {page.crop_box}")
    
    pages = doc.pages                      # property, не метод!
    assert len(pages) == doc.num_pages
    
    # ── ContentStream ──────────────────────────────────────────────────
    cs = page.content_stream()
    print(f"\nContentStream: length={cs.length}, operations={len(cs.operations)}")
    for op in cs.operations[:5]:
        print(f"  {op.operator} {op.operands}")
    
    # ── Class hierarchy ────────────────────────────────────────────────
    elements = page.elements()
    print(f"\nTotal elements: {len(elements)}")
    
    for elem in elements:
        assert isinstance(elem, PageElement)  # базовая проверка
        
        if elem.element_type == ElementType.TEXT:
            print(f"  TEXT: \"{elem.text[:40]}\" font={elem.font_name} size={elem.font_size} page={elem.page}")
        
        elif elem.element_type == ElementType.PATH:
            pt = PathType(elem.path_type)
            print(f"  PATH: {pt.name} fill={elem.fill_color} stroke={elem.stroke_color}")
        
        elif elem.element_type == ElementType.IMAGE:
            print(f"  IMAGE: {elem.width}x{elem.height} {elem.color_space} matrix={elem.matrix}")

    # ── Типизированные методы ──────────────────────────────────────────
    print(f"\nText: {len(page.text())}, Paths: {len(page.paths())}, Images: {len(page.images())}")
    
    # Проверка иерархии
    if page.text():
        t = page.text()[0]
        assert isinstance(t, PageElement)
        print(f"text()[0] is PageElement: True")
    
    # ── Error handling ─────────────────────────────────────────────────
    try:
        parse(b"not a pdf")
    except PDFParseError as e:
        print(f"PDFParseError: {e}")

if __name__ == "__main__":
    main()
```

**Критерии:**
- `python demo/demo_pythonic_api.py tests/fixtures/simple.pdf` — выполняется без ошибок.
- `maturin develop && python demo/demo_hello.py` — работает.
- `maturin develop && python demo/demo_parser.py tests/fixtures/simple.pdf` — работает.
- `maturin develop && python demo/demo_elements.py tests/fixtures/simple.pdf` — работает (с обновлённым `doc.pages` и `ElementType`).

---

### Задача 7: Python unit-тесты

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `tests/test_pythonic_api.py` (новый)
- `pdf_core/src/document.rs` (возможно: добавить `is_encrypted()`)
- `pdf_core/src/page.rs` (возможно: добавить `crop_box()`)

**Описание:**

Написать Python тесты на новый API. Если для тестов нужны методы в `pdf_core`, которые отсутствуют (`is_encrypted()`, `crop_box()`), добавить их.

```python
"""Tests for the Pythonic API: parse(), enums, class hierarchy, ContentStream."""
import pytest
import tempfile
import os
from pathlib import Path
from pager_pdf_parser import (
    parse, Document, Page, PageElement,
    TextElement, PathElement, ImageElement,
    ContentStream, Operation,
    ElementType, PathType, PDFParseError,
)

# ── parse() ───────────────────────────────────────────────────────────

def test_parse_str():
    """parse() accepts a file path string."""
    doc = parse("tests/fixtures/simple.pdf")
    assert isinstance(doc, Document)

def test_parse_path():
    """parse() accepts pathlib.Path."""
    doc = parse(Path("tests/fixtures/simple.pdf"))
    assert isinstance(doc, Document)

def test_parse_bytes():
    """parse() accepts bytes of a PDF."""
    with open("tests/fixtures/simple.pdf", "rb") as f:
        data = f.read()
    doc = parse(data)
    assert isinstance(doc, Document)

def test_parse_invalid_bytes():
    """parse() raises PDFParseError for invalid PDF bytes."""
    with pytest.raises(PDFParseError):
        parse(b"not a valid pdf")

def test_parse_missing_file():
    """parse() raises FileNotFoundError for missing files."""
    with pytest.raises(FileNotFoundError):
        parse("/tmp/nonexistent_pdf_file_12345.pdf")

def test_parse_wrong_type():
    """parse() raises TypeError for unsupported argument types."""
    with pytest.raises(TypeError):
        parse(42)

# ── Document ──────────────────────────────────────────────────────────

def test_document_header():
    doc = parse("tests/fixtures/simple.pdf")
    assert doc.header.startswith("PDF-")

def test_document_pages_property():
    """doc.pages is a property, not a method."""
    doc = parse("tests/fixtures/simple.pdf")
    pages = doc.pages
    assert isinstance(pages, list)
    assert len(pages) == doc.num_pages
    assert isinstance(pages[0], Page)

def test_document_getitem():
    doc = parse("tests/fixtures/simple.pdf")
    assert isinstance(doc[0], Page)
    assert doc[0].number == 1

def test_document_getitem_out_of_range():
    doc = parse("tests/fixtures/simple.pdf")
    with pytest.raises(IndexError):
        _ = doc[10000]

def test_document_is_encrypted():
    doc = parse("tests/fixtures/simple.pdf")
    assert isinstance(doc.is_encrypted, bool)

# ── Page ──────────────────────────────────────────────────────────────

def test_page_crop_box():
    doc = parse("tests/fixtures/simple.pdf")
    page = doc[0]
    cb = page.crop_box
    assert len(cb) == 4
    assert all(isinstance(v, float) for v in cb)

# ── Class hierarchy ───────────────────────────────────────────────────

def test_text_element_is_page_element():
    doc = parse("tests/fixtures/simple.pdf")
    texts = doc[0].text()
    if texts:
        assert isinstance(texts[0], PageElement)
        assert isinstance(texts[0], TextElement)

def test_element_type_enum():
    doc = parse("tests/fixtures/simple.pdf")
    elements = doc[0].elements()
    for elem in elements:
        assert elem.element_type in (1, 2, 3)
        assert ElementType(elem.element_type) in (
            ElementType.TEXT, ElementType.PATH, ElementType.IMAGE
        )

def test_image_element_has_matrix():
    doc = parse("tests/fixtures/simple.pdf")
    images = doc[0].images()
    for img in images:
        assert hasattr(img, 'matrix')
        m = img.matrix
        assert len(m) == 6
        assert all(isinstance(v, float) for v in m)

# ── ContentStream / Operation ─────────────────────────────────────────

def test_content_stream():
    doc = parse("tests/fixtures/simple.pdf")
    cs = doc[0].content_stream()
    assert isinstance(cs, ContentStream)
    assert isinstance(cs.raw, bytes)
    assert isinstance(cs.length, int)
    assert isinstance(cs.operations, list)

def test_operations():
    doc = parse("tests/fixtures/simple.pdf")
    cs = doc[0].content_stream()
    for op in cs.operations:
        assert isinstance(op, Operation)
        assert isinstance(op.operator, str)
        assert isinstance(op.operands, list)

# ── Enums ─────────────────────────────────────────────────────────────

def test_element_type_int_enum():
    assert ElementType.TEXT == 1
    assert ElementType.PATH == 2
    assert ElementType.IMAGE == 3

def test_path_type_int_enum():
    assert PathType.FILL == 1
    assert PathType.STROKE == 2
    assert PathType.FILL_STROKE == 3
    assert PathType.CLIP == 4

def test_element_type_comparison():
    """IntEnum values compare equal to their integer equivalents."""
    assert ElementType.TEXT == 1
    assert 1 == ElementType.TEXT
    assert ElementType.TEXT is ElementType(1)
```

**Критерии:**
- `pytest tests/test_pythonic_api.py -v` — все тесты проходят.
- Минимум 18 тестов, покрывающих: `parse()` (6 тестов), `Document` (4), `Page` (1), классовая иерархия (3), `ContentStream`/`Operation` (2), enums (3).
- Все тесты используют публичный API из `pager_pdf_parser` (не `_core`).

---

## Волны исполнения

### Wave 1 — Независимые фундаментальные типы (параллельно)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **1** | `python/src/error.rs`, `python/src/content_stream.rs`, `python/src/lib.rs` | `PDFParseError` + `ContentStream` + `Operation` |
| **2** | `python/pager_pdf_parser/__init__.py` | Python-side IntEnum (`ElementType`, `PathType`), ре-экспорты |

*Задачи 1 и 2 не зависят друг от друга. Задача 2 не требует переименования нативного модуля в `_core` на этом этапе — IntEnum-ы можно импортировать из `__init__.py`, а нативные типы — через прямой импорт из нативного модуля.*

### Wave 2 — Рефакторинг + иерархия (последовательно, зависит от Wave 1)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **3** | `python/src/{lib, document, page, elements, conversion}.rs` | Разбиение `lib.rs` на модули (чистый рефакторинг) |
| **4** | `python/src/elements.rs`, `python/src/page.rs`, `python/src/lib.rs` | Иерархия `PageElement` → `TextElement`/`PathElement`/`ImageElement` |
| **5** | `python/src/lib.rs`, `python/src/document.rs`, `python/src/page.rs` | `parse()`, `Document.pages`/`__getitem__`/`is_encrypted`/`header`, `Page.crop_box` |

*Задачи выполняются строго последовательно: задача 4 переписывает код, который задача 3 только перенесла; задача 5 добавляет фичи, использующие новую иерархию из задачи 4.*

### Wave 3 — Демо, тесты, финализация (параллельно после Wave 2)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **6** | `demo/demo_*.py` (обновление + новый) | Обновление демо-скриптов + `demo/demo_pythonic_api.py` |
| **7** | `tests/test_pythonic_api.py` | Python unit-тесты |

*Задачи 6 и 7 могут выполняться параллельно, но задача 7 технически проверяет API, которое демонстрирует задача 6. Рекомендуется сначала задача 5 + задача 6 (чтобы убедиться, что API работает), затем задача 7.*

---

## Риски

| Риск | Вероятность | Влияние | Смягчение |
|------|-------------|---------|-----------|
| PyO3 `extends` сложности с возвращаемыми типами из `#[pymethods]`: `Vec<Py<PyPageElement>>` может не работать с подклассами | Medium | High | Протестировать на Wave 2 немедленно после реализации задачи 4; fallback — оставить tagged union и добавить Python-side wrapper-классы |
| Переименование нативного модуля в `_core` ломает maturin-сборку или импорты | Medium | High | Протестировать на задаче 3; fallback — оставить имя `pager_pdf_parser`, использовать `__init__.py` для ре-экспорта |
| `parse()` с bytes через `extract::<Vec<u8>>()` может не передать владение корректно в PyO3 0.26 | Low | Medium | Тестировать в задаче 5 с реальным PDF; при необходимости принимать `&[u8]` через `PyBytes::data()` |
| Конфликт `#[getter] fn pages` и `fn pages()` в PyO3: обе аннотации на одном имени | Medium | Medium | Принято решение: удалить метод `pages()`, оставить только getter. Это breaking change, документирован. |
| `PyClassInitializer` не поддерживает `#[new]` для конструирования из Rust без Python-вызова | Low | Medium | Конструировать элементы только в методах `PyPage` через `PyClassInitializer::new(base).add_subclass(child).into_py(py)` |
| `Document.__getitem__` конфликтует с существующим `get_object()` (разная семантика) | Low | Low | `__getitem__` для доступа к страницам по индексу, `get_object(id, gen)` для доступа к косвенным объектам. Разные сигнатуры, конфликта нет. |
| Старый код пользователей ломается: `doc.pages()` → `AttributeError`, `img.ctm` → `AttributeError` | Medium | Medium | Документировать breaking changes в `CHANGELOG.md`; оставить deprecated `version` getter; для `pages()` обратной совместимости нет. |
| `pdf_core::Document` не имеет метода `is_encrypted()` | Medium | Medium | Добавить в `pdf_core` проверку наличия ключа `/Encrypt` в trailer dictionary (3 строки кода) |
| `pdf_core::Page` не имеет `crop_box()` getter | Medium | Medium | Добавить в `pdf_core` чтение `/CropBox` из page-словаря с fallback на `/MediaBox` (~10 строк кода) |

---

## Ограничения текущего этапа (out of scope)

- **Ленивая токенизация `ContentStream.operations`** — операции парсятся eagerly в конструкторе. Ленивая токенизация (через `OnceCell`/`RefCell`) — на Этапе 06 (оптимизация).
- **Поддержка Form XObjects в `ContentStream`** — не извлекаются, не отображаются.
- **Типизированный `PDFVersion` класс** — `Document.header` возвращает строку (`"PDF-1.4"`), а не объект `PDFVersion`.
- **Унификация `PathElement.fill_color` / `stroke_color`** — сохраняем оба поля, не вводим единое поле `color`. По API-спеке `PathElement.color` зарезервировано для будущего, пока оставляем два отдельных.
- **Inline images в `ContentStream`** — не парсятся (аналогично ограничению Этапа 03).
- **Сериализация элементов в JSON/dict** — не реализуется на этом этапе.
- **Расширенная информация о шрифтах** — `TextElement.font_name` остаётся `str | None`, без информации о кодировке, типе шрифта, встроенных данных.
- **Декодирование текста с CMap/ToUnicode** — остаётся на Этап 06.

---

## Примечания

- **Порядок выполнения волн критичен.** Нельзя приступать к задаче 4 (иерархия классов) до завершения задачи 3 (разбиение на модули), так как рефакторинг создаёт файлы, которые задача 4 будет переписывать.
- **PyO3 `extends` — ключевая техническая сложность этапа.** Необходимо убедиться, что `PyClassInitializer` работает с `#[pyclass(subclass)]` в версии PyO3, используемой проектом. Проверить сразу после реализации задачи 4.
- **Переименование нативного модуля в `_core`** — обсудить с пользователем до реализации задачи 3. Альтернатива без переименования проще, но требует аккуратного управления импортами в `__init__.py`.
- **`Document.pages` как getter вместо метода** — основной breaking change этапа. Все внутренние демо-скрипты и тесты обновляются. Внешние пользователи пока отсутствуют (v0.1.0, пре-релиз).
- **`ElementType` и `PathType` как Python IntEnum** — значения (`1, 2, 3, 4`) совпадают со старыми int-константами, что обеспечивает частичную обратную совместимость: код `element_type == 1` продолжает работать, но рекомендуется `element_type == ElementType.TEXT`.
- **`ImageElement.matrix`** — переименование с `ctm` на `matrix` для соответствия API-спеке. Поле содержит ту же 6-элементную матрицу трансформации.
- **`PageElement.page`** — номер страницы (1-based), заполняется при конструировании элемента в `PyPage.elements()`.
- **`Document.is_encrypted`** — если в `pdf_core::Document` нет такого метода, добавить проверку `trailer_dict.has("/Encrypt")` (3 строки в `pdf_core/src/document.rs`).
- **`Page.crop_box`** — если в `pdf_core::Page` нет геттера, добавить чтение `/CropBox` из словаря страницы с fallback на `media_box`.
- **Функция `parse()` — проверка типов через `isinstance`:** PyO3 0.26 предоставляет `Bound::is_instance_of::<T>()` для проверки типов Python из Rust. Для pathlib потребуется получить тип через `py.import("pathlib")?.getattr("Path")?`.

