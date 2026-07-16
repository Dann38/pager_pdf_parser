# Этап 02: Базовый парсинг — xref, объекты, потоки

**Статус:** ⚪ запланировано
**Дата создания:** 2026-07-16
**Зависимости:** Этап 01 (инициализация проекта)
**Связанные документы:**
- [ADR-00002: Выбор базового крейта](../project/adr/00002-base-crate-choice.md) — выбран `pdf-syntax` v0.5
- [Модель данных: PDF Document](../project/models/pdf-document.md)
- [Архитектура проекта](../project/architecture.md)
- [API-спека: Python-интерфейс](../project/api/parser-api.md)
- [Глобальный план](global.md)

---

## Вход

- Проект инициализирован (Stage 01 done): Cargo workspace работает, `maturin develop` собирает пакет, `import pager_pdf_parser` работает.
- `pdf-syntax = "0.5"` добавлен в `pdf_core/Cargo.toml`.
- Все файлы `pdf_core/src/` — плейсхолдеры (только `// placeholder`). Исключение: `error.rs` содержит `PdfError::Parse(String)`.
- `pdf-syntax` v0.5.6 предоставляет: `Pdf::new()`, `XRef`, `Object`, `Dict`, `Array`, `Stream`, `Page`, `Pages`, `ContentStream`-итераторы, авто-декомпрессию потоков, автовосстановление xref.

## Выход

- `pdf_core::Document::parse(bytes: &[u8])` парсит PDF и возвращает `Document` со всеми страницами.
- `pdf_core::Document` предоставляет: `pages()`, `xref()`, `trailer()`, `metadata()`, `get_object(id, gen)`.
- `pdf_core::Page` предоставляет: `number`, `media_box`, `content_stream()`, `resources()`.
- `pdf_core::objects::Primitive` — собственная модель примитивов (Null, Bool, Integer, Float, Name, String, Array, Dict, Stream, Ref), построенная поверх `pdf_syntax::Object`.
- Потоки контента декомпрессируются через `pdf_syntax` (flate2 под капотом).
- Python-биндинги: `Document.parse(filepath)` возвращает PyDocument с доступом к страницам, трейлеру.
- Демо `demo/demo_parser.py` парсит тестовый PDF и печатает: версию, кол-во страниц, кол-во объектов, размеры страниц.

## Критерии приёмки

1. `cargo test -p pdf_core` — все юнит-тесты проходят (включая тесты на некорректные/битые PDF).
2. `maturin develop && python demo/demo_parser.py tests/fixtures/simple.pdf` — печатает корректную информацию о документе.
3. `pdf_core::Document::parse()` падает не раньше чем при обращении к конкретной странице/объекту — lazy parsing.
4. На битом PDF (повреждённый xref, битый stream) библиотека возвращает `PdfError`, а не паникует.
5. `Primitive`-модель покрывает все 10 типов из [pdf-document.md](../project/models/pdf-document.md).
6. `Document::pages()` возвращает вектор `Page` с заполненными `media_box`, `number`.

---

## Задачи

### Задача 1: Расширение типов ошибок (`pdf_core/src/error.rs`)

**Исполнитель:** coder
**Приоритет:** high
**Файлы:** `pdf_core/src/error.rs`

**Описание:**
Расширить `PdfError` для покрытия всех вариантов сбоя на этапе парсинга:

```rust
#[derive(Error, Debug)]
pub enum PdfError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("not a valid PDF: {0}")]
    InvalidFormat(String),

    #[error("xref table error: {0}")]
    XRef(String),

    #[error("object not found: {0} {1} R")]
    ObjectNotFound(i32, i32),

    #[error("stream decode error: {0}")]
    StreamDecode(String),

    #[error("encrypted document (not supported)")]
    Encrypted,

    #[error("unsupported feature: {0}")]
    Unsupported(String),

    #[error("{0}")]
    Other(String),
}
```

Предусмотреть `impl From<pdf_syntax::LoadPdfError> for PdfError`.

---

### Задача 2: Примитивы — собственная модель объектов (`pdf_core/src/objects/`)

**Исполнитель:** coder
**Приоритет:** high
**Файлы:**
- `pdf_core/src/objects/primitives.rs`
- `pdf_core/src/objects/reference.rs`
- `pdf_core/src/objects/dict.rs`
- `pdf_core/src/objects/stream.rs`
- `pdf_core/src/objects/mod.rs`

**Описание:**
Построить собственную объектную модель PDF, соответствующую [модели данных](../project/models/pdf-document.md). Это слой абстракции над `pdf_syntax::Object`, чтобы:
- Не зависеть от API `pdf-syntax` во внешнем коде.
- Иметь полный контроль над именами типов и методами.
- Возможность заменить `pdf-syntax` на другой крейт/свой парсер без переписывания остального кода.

#### 2a. `primitives.rs`
```rust
pub enum Primitive {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    Name(String),           // храним без префикса "/"
    String(Vec<u8>),        // бинарная строка
    Array(Vec<Primitive>),
    Dict(PdfDict),
    Stream(PdfStream),
    Ref(PdfRef),
}
```
Реализовать `TryFrom<&pdf_syntax::Object<'_>> for Primitive` (рекурсивная конвертация с учётом `MaybeRef`).

#### 2b. `reference.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PdfRef { pub id: i32, pub generation: i32 }
```
Реализовать `From<pdf_syntax::ObjectIdentifier>` и `From<pdf_syntax::ObjRef>`.

#### 2c. `dict.rs`
```rust
#[derive(Debug, Clone)]
pub struct PdfDict {
    entries: Vec<(String, Primitive)>,  // ключ — Name без "/"
}
impl PdfDict {
    pub fn get(&self, key: &str) -> Option<&Primitive>;
    pub fn get_name(&self, key: &str) -> Option<&str>;
    pub fn get_int(&self, key: &str) -> Option<i64>;
    pub fn get_dict(&self, key: &str) -> Option<&PdfDict>;
    pub fn get_array(&self, key: &str) -> Option<&[Primitive]>;
}
```

#### 2d. `stream.rs`
```rust
#[derive(Debug, Clone)]
pub struct PdfStream {
    pub dict: PdfDict,
    pub data: Vec<u8>,             // сырые (сжатые) данные
    pub decoded: Option<Vec<u8>>,  // декомпрессированные (лениво)
}
impl PdfStream {
    pub fn decode(&mut self) -> Result<&[u8], PdfError>;
}
```

**Критерии приёмки:**
- `Primitive` покрывает все 10 типов из модели данных.
- `TryFrom<&pdf_syntax::Object<'_>>` конвертирует рекурсивно (Dict → PdfDict, Array → Vec<Primitive>, Stream → PdfStream).
- Косвенные ссылки (`MaybeRef`) разрешаются через xref (передаётся отдельным параметром).

---

### Задача 3: XRef-таблица (`pdf_core/src/parser/xref.rs`)

**Исполнитель:** coder
**Приоритет:** high
**Файлы:**
- `pdf_core/src/parser/xref.rs`
- `pdf_core/src/parser/mod.rs`

**Описание:**
Создать обёртку над `pdf_syntax::XRef`, предоставляющую:
```rust
pub struct XRefTable { /* wraps pdf_syntax::XRef */ }

impl XRefTable {
    pub fn root_id(&self) -> PdfRef;
    pub fn get_object(&self, id: PdfRef) -> Result<Primitive, PdfError>;
    pub fn has_optional_content(&self) -> bool;
}
```

Ключевая функция `get_object(id, gen)`:
1. Запросить `pdf_syntax::XRef` (вызов через `Pdf.objects()`, отфильтрованный по ObjectIdentifier).
2. Разрешить `MaybeRef` → конвертировать `pdf_syntax::Object` → `Primitive`.
3. Вернуть `Err(PdfError::ObjectNotFound)` если объект не найден.

**Критерии:**
- `get_object(1, 0)` возвращает корневой catalog-dict.
- `get_object(99999, 0)` возвращает `Err(ObjectNotFound)`.
- XRef с авто-восстановлением: битая таблица не вызывает панику (`pdf-syntax` делает это автоматически).

---

### Задача 4: Документ (`pdf_core/src/parser/document.rs`)

**Исполнитель:** coder
**Приоритет:** high
**Файлы:**
- `pdf_core/src/parser/document.rs`
- `pdf_core/src/page.rs` (обновить)

**Описание:**
Реализовать `Document` — центральную структуру ядра:

```rust
pub struct Document {
    data: Vec<u8>,                // владеет сырыми байтами PDF
    inner: pdf_syntax::Pdf,       // pdf-syntax документ
    xref: XRefTable,              // наша обёртка
    pages: Vec<Page>,             // страницы (ленивая загрузка — заполняется при обращении)
    trailer: PdfDict,             // trailer dictionary
    version: String,              // "1.7", "2.0"
}

impl Document {
    pub fn parse(data: Vec<u8>) -> Result<Self, PdfError>;
    pub fn pages(&self) -> &[Page];
    pub fn xref(&self) -> &XRefTable;
    pub fn trailer(&self) -> &PdfDict;
    pub fn metadata(&self) -> Option<&PdfDict>;
    pub fn version(&self) -> &str;
    pub fn num_pages(&self) -> usize;
    pub fn get_object(&self, id: i32, gen: i32) -> Result<Primitive, PdfError>;
}
```

#### Логика `parse()`:
1. Создать `pdf_syntax::Pdf::new(PdfData::from(data))?` — парсинг xref + objects.
2. Пройти дерево страниц: `pdf.pages()` → для каждой `pdf_syntax::Page` создать `pdf_core::Page`.
3. Извлечь trailer: корневой catalog через `pdf.xref().root_id()` → `get_object()`.
4. Извлечь metadata: `pdf.metadata()` → конвертировать в `PdfDict`.

#### Ленивая загрузка страниц:
- При `pages()` — если pages ещё не заполнен, пройти дерево страниц.
- Каждая `Page` при создании **не парсит** content stream — только заполняет `number`, `media_box`, `crop_box`, `rotation`.

#### Обновление `page.rs`:
```rust
pub struct Page {
    pub number: u32,
    pub media_box: Rect,
    pub crop_box: Option<Rect>,
    pub rotation: u16,
    content_stream: Option<Vec<u8>>,  // сырой content stream (лениво)
}

pub struct Rect {
    pub x0: f64, pub y0: f64,
    pub x1: f64, pub y1: f64,
}
```

**Критерии:**
- `Document::parse()` на валидном PDF возвращает `Ok(Document)`.
- `Document::parse()` на файле без заголовка `%PDF-` возвращает `Err(InvalidFormat)`.
- Трейлер содержит `/Root` ссылку на catalog.
- `num_pages()` возвращает корректное число страниц (сравнить с `pdfinfo`).

---

### Задача 5: Content Stream — декомпрессия (`pdf_core/src/parser/stream.rs`)

**Исполнитель:** coder
**Приоритет:** medium
**Файлы:** `pdf_core/src/parser/stream.rs`

**Описание:**
Реализовать обработку content stream-ов страниц:

```rust
pub fn decode_content_stream(page: &pdf_syntax::Page) -> Result<Vec<u8>, PdfError>;
```

Использовать:
1. `page.page_stream()` — получить сырые байты объединённого content stream (pdf-syntax уже объединяет массив потоков).
2. Если сырые байты сжаты (FlateDecode через `/Filter`) — `pdf_syntax::Stream::decoded()` или напрямую `flate2::read::ZlibDecoder`.
3. Вернуть декомпрессированные байты операторов контента.

Также реализовать декомпрессию произвольного `PdfStream`:
```rust
impl PdfStream {
    pub fn ensure_decoded(&mut self) -> Result<&[u8], PdfError> {
        if self.decoded.is_none() {
            self.decoded = Some(decode_stream_data(&self.dict, &self.data)?);
        }
        Ok(self.decoded.as_ref().unwrap())
    }
}
```

**Критерии:**
- Content stream от простого текстового PDF декомпрессируется в читаемый текст операторов (BT/ET, Tj, etc.).
- На потоке без сжатия `ensure_decoded()` возвращает те же байты.
- На битом zlib-потоке возвращается `Err(StreamDecode(...))`, а не паника.

---

### Задача 6: Демо — базовый парсинг PDF (`demo/demo_parser.py`)

**Исполнитель:** coder
**Приоритет:** high
**Файлы:**
- `python/src/lib.rs` (расширить PyO3-биндинги)
- `demo/demo_parser.py`

**Описание:**

#### 6a. Python-биндинги (минимальный набор для демо)
```rust
// python/src/lib.rs
#[pyclass]
struct PyDocument { inner: pdf_core::Document }

#[pymethods]
impl PyDocument {
    #[staticmethod]
    fn parse(path: &str) -> PyResult<PyDocument>;
    fn num_pages(&self) -> usize;
    fn version(&self) -> String;
    fn pages(&self) -> Vec<PyPage>;  // (пока без ленивости — для простоты)
}

#[pyclass]
struct PyPage {
    number: u32,
    media_box: (f64, f64, f64, f64),
    rotation: u16,
}
```

#### 6b. Демо-скрипт
```python
# demo/demo_parser.py
import sys
from pager_pdf_parser import Document

path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"
doc = Document.parse(path)

print(f"PDF Version: {doc.version}")
print(f"Pages: {doc.num_pages}")
print(f"Trailer keys: {list(doc.trailer.keys())}")
print(f"Metadata: {doc.metadata}")

for i, page in enumerate(doc.pages):
    print(f"  Page {page.number}: {page.media_box}, rotation={page.rotation}°")
```

**Критерии:**
- `python demo/demo_parser.py tests/fixtures/simple.pdf` выводит корректную информацию.
- `python -c "from pager_pdf_parser import Document; d = Document.parse('tests/fixtures/simple.pdf'); print(d.num_pages)"` работает.

---

### Задача 7: Тестовый PDF-файл (`tests/fixtures/`)

**Исполнитель:** coder
**Приоритет:** medium
**Файлы:** `tests/fixtures/simple.pdf`

**Описание:**
Создать минимальный валидный PDF-файл (можно сгенерировать скриптом или вручную написать через текстовый редактор — PDF допускает текстовое представление). Требования:

- 1 страница, размер Letter (612×792 pt).
- 1 текстовый объект: «Hello, Pager!».
- Content stream без сжатия (plain text) или с FlateDecode.
- Валидный xref + trailer.
- Без шифрования, без object streams, без инкрементальных обновлений.

Альтернативно: использовать `tests/fixtures/simple.pdf` из pdf-syntax или сгенерировать его через Python (`reportlab`).

---

### Задача 8: Документирование

**Исполнитель:** documenter
**Приоритет:** low
**Файлы:**
- `docs/project/adr/00003-lazy-parsing-strategy.md` (новый)
- `docs/project/research.md` (обновить)
- `docs/project/architecture.md` (обновить при необходимости)

**Описание:**

#### 8a. ADR-00003: стратегия ленивого парсинга
Оформить архитектурное решение:
- **Контекст:** `pdf-syntax` уже предоставляет lazy-parsing (`Dict`, `Array`, `Stream` — zero-copy slices). Наш слой `pdf_core` должен сохранить это свойство для content streams и элементов.
- **Альтернативы:** полная загрузка всего в память; гибридный подход (trailer/pages сразу, content streams лениво).
- **Решение:** trailer и метаданные парсятся сразу при `Document::parse()`. Дерево страниц проходится сразу (заполняются media_box, rotation). Content streams и элементы остаются ленивыми — парсятся при первом вызове `page.elements()` / `page.content_stream()`.
- **Последствия:** быстрый старт для больших PDF; задержка при первом обращении к странице.

#### 8b. Обновление research.md
Закрыть вопросы этапа:
- «Как спроектировать объектную модель для базовых элементов PDF?» → выполнено (primitive-модель).
- «Как организовать lazy parsing для больших PDF?» → выполнено (ADR-00003).

#### 8c. Обновление architecture.md
Уточнить раздел «Поток данных» — добавить детали lazy parsing, схему с этапом resolve ссылок.

---

### Задача 9: Юнит-тесты (`pdf_core/tests/`)

**Исполнитель:** coder
**Приоритет:** medium
**Файлы:**
- `pdf_core/tests/integration_test.rs`
- `tests/test_document.py`

**Описание:**

#### 9a. Rust-тесты
```rust
// pdf_core/tests/integration_test.rs
#[test]
fn parse_simple_pdf() {
    let data = std::fs::read("tests/fixtures/simple.pdf").unwrap();
    let doc = Document::parse(data).unwrap();
    assert_eq!(doc.num_pages(), 1);
    assert!(!doc.version().is_empty());
}

#[test]
fn parse_empty_file() {
    let result = Document::parse(b"not a pdf".to_vec());
    assert!(result.is_err());
}

#[test]
fn pages_have_media_box() {
    let doc = Document::parse(read_fixture("simple.pdf")).unwrap();
    let page = &doc.pages()[0];
    assert!(page.media_box.x1 > page.media_box.x0);
    assert!(page.media_box.y1 > page.media_box.y0);
}

#[test]
fn get_object_root() {
    let doc = Document::parse(read_fixture("simple.pdf")).unwrap();
    let root = doc.get_object(doc.xref().root_id());
    assert!(root.is_ok());
}
```

#### 9b. Python-тесты
```python
# tests/test_document.py
def test_parse_simple_pdf():
    from pager_pdf_parser import Document
    doc = Document.parse("tests/fixtures/simple.pdf")
    assert doc.num_pages == 1
    assert doc.version.startswith("1.")
```

---

## Порядок выполнения

Задачи должны выполняться в порядке зависимостей:

```
Задача 1 (error) ──┐
                    ├── Задача 2 (primitives) ── Задача 3 (xref) ── Задача 4 (document)
                    │                                                    │
                    │                          Задача 5 (stream) ────────┤
                    │                                                    │
                    │                          Задача 7 (fixtures) ──────┤
                    │                                                    │
                    └────────────────────────────────────────────────────┼── Задача 6 (demo+python)
                                                                         │
                                                                         └── Задача 9 (tests)
                                                                                │
                                                                                └── Задача 8 (docs)
```

### Рекомендуемые инкременты (3 волны):

**Волна 1** (запустить парсинг): Задачи 1, 2, 3, 4, 7.
После этой волны `Document::parse()` работает, `demo/demo_parser.py` печатает информацию о документе.

**Волна 2** (декомпрессия + python): Задачи 5, 6.
После этой волны content stream доступен в Python, страницы имеют размеры.

**Волна 3** (качество): Задачи 8, 9.
Тесты, ADR, документация.

---

## Риски

| Риск | Вероятность | Влияние | Смягчение |
|------|-------------|---------|-----------|
| `pdf-syntax` v0.5 не парсит некоторые PDF (новый крейт) | Средняя | Высокое | Тесты на реальных PDF из разных источников; `lopdf` как запасной вариант (ADR-00002) |
| Разбежка между нашей Primitive-моделью и pdf-syntax Object | Средняя | Среднее | Строго следовать модели из `pdf-document.md`; конвертация через `TryFrom` — изолирует разницу |
| zlib-декомпрессия падает на некорректных потоках | Низкая | Среднее | `flate2` + `pdf-syntax` оба имеют fallback; оборачивать в `PdfError::StreamDecode` |
| Сложность конвертации `MaybeRef` (разрешение ссылок) | Средняя | Среднее | `pdf-syntax` разрешает ссылки в `Dict::get<T>()`; наш слой должен делать то же самое при построении `PdfDict` |
| Минимальный тестовый PDF может быть неполным | Низкая | Низкое | Использовать также простой PDF из открытых источников (например, спецификация PDF 1.7 appendix H) |

---

## Примечания

- **Не извлекать элементы контента (текст, пути, изображения) на этом этапе** — это задача Этапа 03. Content stream должен быть доступен как сырые байты + декомпрессия.
- **Не оптимизировать** — `clone()` там, где нужно; профилирование и zero-copy — на Этапе 06.
- **Не реализовывать параллелизм** — Rayon добавляется на Этапе 06.
- **Следовать контракту fail-safe:** паника в Rust-коде недопустима. Все Err должны быть `PdfError`.
- Все публичные методы `pdf_core` должны иметь doc-комментарии (`///`).
