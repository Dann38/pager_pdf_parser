# Этап 03: Извлечение базовых элементов — текст, пути, изображения

**Статус:** ⚪ запланировано  
**Дата создания:** 2026-07-16  
**Зависимости:** Этап 02 (базовый парсинг: xref, объекты, потоки)  
**Связанные документы:**
- [Модель данных: PDF Document](../project/models/pdf-document.md)
- [API-спека: Python-интерфейс](../project/api/parser-api.md)
- [Архитектура проекта](../project/architecture.md)
- [Глобальный план](global.md)
- [Этап 02: Базовый парсинг](00002-basic-parsing.md)

---

## Вход

- `pdf_core::Document` умеет парсить PDF, предоставляет доступ к `pages()`, `xref()`, `trailer()`, `get_object()`.
- Модель примитивов (`Primitive`, `PdfDict`, `PdfStream`, `PdfRef`) полностью реализована в `pdf_core/src/objects/`.
- `pdf_core::Page` хранит `number`, `media_box`, `crop_box`, `rotation`, `resources`.
- Потоки контента декомпрессируются через `flate2`/`pdf_syntax`.
- Python-биндинги (`PyDocument`, `PyPage`) работают — есть доступ к страницам, метаданным, trailer.
- `pdf_core/src/elements/` — содержит только плейсхолдеры (`// placeholder`).

## Выход

- Полноценный парсер content stream-ов PDF: текстовые блоки, векторные пути, изображения (XObjects).
- Graphics state machine: отслеживание CTM, цвета, шрифта, толщины линий через стек `q`/`Q`.
- Текстовый движок: извлечение `Tj`/`TJ`-текстовых фрагментов с позицией, шрифтом, размером, цветом.
- Путевой движок: построение `PathElement` из операторов `m`/`l`/`c`/`re`/`h` с цветом и типом заливки.
- Разрешение Image XObjects: извлечение `ImageElement` с декодированными бинарными данными.
- Python-биндинги: `Page.elements()`, `Page.text()`, `Page.paths()`, `Page.images()`, классы `TextElement`/`PathElement`/`ImageElement`.
- Демонстрационный скрипт `demo/demo_elements.py`.

## Критерии приёмки

1. `cargo test -p pdf_core` — все юнит-тесты проходят (tokenizer, graphics state, extractor).
2. `maturin develop && python demo/demo_elements.py tests/fixtures/simple.pdf` — извлекает элементы из страницы.
3. Текстовые элементы содержат: `text` (строка), `font_size` (float), `position` (x, y в координатах страницы).
4. Путевые элементы содержат: `path_type` (fill/stroke/fill_stroke/clip), `points` (список точек), `color` (RGB).
5. Image элементы содержат: `image_data` (bytes), `width`, `height`, `color_space`, позицию/bbox.
6. Graphics state отслеживает `q`/`Q` (save/restore) — вложенные трансформации корректно обрабатываются.
7. На странице без элементов возвращается пустой вектор (не паника).
8. Операторы `Do` с некорректной ссылкой на XObject не вызывают панику — элемент пропускается с предупреждением в лог.
9. Цвета из `RG`/`rg`/`G`/`g` корректно конвертируются в RGB (0..1).

---

## Задачи

### Задача 1: Токенизатор content stream-а (`pdf_core/src/elements/operations.rs`)

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `pdf_core/src/elements/operations.rs` (новый)
- `pdf_core/src/elements/mod.rs` (обновить)

**Описание:**
Реализовать парсер PDF content stream, который принимает сырые байты (декодированный content stream) и возвращает вектор `Operation`.

#### Модель данных:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub operator: String,      // "Tj", "BT", "Do", "m", "l", etc.
    pub operands: Vec<Operand>, // аргументы
}

#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    Integer(i64),
    Float(f64),
    Name(String),
    String(Vec<u8>),
    Array(Vec<Operand>),
    Dict(Vec<(String, Operand)>), // inline dict: << /Key /Val >>
}
```

#### Логика парсинга:

Content stream состоит из последовательности токенов: операнды накапливаются до встречи оператора, затем формируется `Operation`. Использовать `memchr` для поиска пробельных разделителей.

**Алгоритм:**
1. Пропустить пробелы и комментарии (`% ... \n`).
2. Определить тип токена по первому символу:
   - `0-9`, `.`, `-`, `+` → число (integer или float)
   - `/` → Name (до пробела или `[`, `]`, `(`, `<`, `/`, `%`)
   - `(` → строка в круглых скобках (с балансировкой `\(`, `\)`)
   - `<` → hex-строка `<48656C6C6F>` (проверить второй символ: если `<` — открытие dict, иначе hex)
   - `[` → массив
   - `<<` → inline dict
   - буква → оператор

3. Накопленные операнды → `Operation { operator, operands }`.
4. Обработать escape-последовательности в строках: `\n`, `\r`, `\t`, `\\`, `\(`, `\)`, `\ddd` (octal).

#### Публичный API:

```rust
pub fn tokenize(data: &[u8]) -> Result<Vec<Operation>, PdfError>;
```

**Критерии:**
- `BT /F1 12 Tf 72 720 Td (Hello) Tj ET` → 9 операций: `BT`, `Tf`(Name, Int), `Td`(Int, Int), `Tj`(String), `ET`.
- Пустой `data` → `Ok(vec![])`.
- `(Hello \(World\)!) Tj` → строка `Hello (World)!`.
- `<48656C6C6F> Tj` → hex-строка `Hello`.
- Вложенный `[1 2 [3 (nested)] /Key]` → массив с рекурсией.
- `<< /Type /XObject /Subtype /Image >>` → inline dict с 2 записями.

---

### Задача 2: Graphics state machine (`pdf_core/src/elements/graphics_state.rs`)

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `pdf_core/src/elements/graphics_state.rs` (новый)
- `pdf_core/src/elements/mod.rs` (обновить)

**Описание:**
Реализовать стековую машину графического состояния PDF, которая отслеживает все параметры, влияющие на отрисовку текста, путей и изображений.

#### Модель данных:

```rust
#[derive(Debug, Clone)]
pub struct GraphicsState {
    // Current transformation matrix (CTM) — 6 чисел: [a, b, c, d, e, f]
    pub ctm: [f64; 6],

    // Text state
    pub text_state: TextState,

    // Path painting state
    pub path_state: PathState,

    // Color state
    pub stroke_color: Color,
    pub fill_color: Color,
}

#[derive(Debug, Clone)]
pub struct TextState {
    pub char_spacing: f64,     // Tc
    pub word_spacing: f64,     // Tw
    pub horizontal_scaling: f64, // Tz (100 = normal)
    pub leading: f64,          // TL
    pub font_name: Option<String>, // из Tf
    pub font_size: Option<f64>,    // из Tf
    pub rendering_mode: u8,    // Tr (0-7)
    pub rise: f64,             // Ts
    pub text_matrix: [f64; 6], // Tm
    pub text_line_matrix: [f64; 6], // Tlm (позиция начала строки)
}

#[derive(Debug, Clone)]
pub struct PathState {
    pub line_width: f64,            // w
    pub line_cap: u8,               // J (0=butt, 1=round, 2=square)
    pub line_join: u8,              // j (0=miter, 1=round, 2=bevel)
    pub miter_limit: f64,           // M
    pub current_point: Option<(f64, f64)>, // последняя точка
    pub path_segments: Vec<PathSegment>,   // накопленные сегменты
}

#[derive(Debug, Clone)]
pub struct PathSegment {
    pub cmd: char,                  // 'M', 'L', 'C', 'Z', 'R'
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone)]
pub enum Color {
    RGB(f64, f64, f64),        // device RGB (0..1)
    Gray(f64),                 // device Gray (0..1)
    CMYK(f64, f64, f64, f64), // device CMYK (0..1)
    Unset,                     // цвет не задан (наследуется)
}
```

#### State stack:

```rust
#[derive(Debug)]
pub struct GraphicsStateStack {
    stack: Vec<GraphicsState>,  // q сохраняет сюда, Q восстанавливает
    current: GraphicsState,
}
```

#### Публичный API:

```rust
impl GraphicsStateStack {
    pub fn new() -> Self;                    // единичная CTM, default-состояния
    pub fn current(&self) -> &GraphicsState;

    pub fn save(&mut self);                  // q — push копию на стек
    pub fn restore(&mut self);               // Q — pop со стека

    pub fn apply_cm(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64);

    pub fn set_line_width(&mut self, w: f64);
    pub fn set_line_cap(&mut self, cap: u8);
    pub fn set_line_join(&mut self, join: u8);
    pub fn set_miter_limit(&mut self, limit: f64);

    pub fn set_stroke_gray(&mut self, g: f64);
    pub fn set_stroke_rgb(&mut self, r: f64, g: f64, b: f64);
    pub fn set_stroke_cmyk(&mut self, c: f64, m: f64, y: f64, k: f64);
    pub fn set_fill_gray(&mut self, g: f64);
    pub fn set_fill_rgb(&mut self, r: f64, g: f64, b: f64);
    pub fn set_fill_cmyk(&mut self, c: f64, m: f64, y: f64, k: f64);

    pub fn set_font(&mut self, name: String, size: f64);  // Tf
    pub fn set_char_spacing(&mut self, cs: f64);           // Tc
    pub fn set_word_spacing(&mut self, ws: f64);           // Tw
    pub fn set_text_leading(&mut self, tl: f64);           // TL
    pub fn set_text_rendering(&mut self, mode: u8);        // Tr
    pub fn set_text_rise(&mut self, rise: f64);            // Ts

    pub fn set_text_matrix(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64); // Tm
    pub fn translate_text(&mut self, tx: f64, ty: f64);    // Td
    pub fn next_line(&mut self);                            // T*

    pub fn move_to(&mut self, x: f64, y: f64);
    pub fn line_to(&mut self, x: f64, y: f64);
    pub fn curve_to(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64);
    pub fn close_path(&mut self);
    pub fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64);
    pub fn clear_path(&mut self);
}
```

**Критерии:**
- `q` → `save()`, затем `cm(2, 0, 0, 2, 100, 200)` → CTM = [2, 0, 0, 2, 100, 200]; `Q` → `restore()` → CTM = [1, 0, 0, 1, 0, 0].
- Глубина стека: 28 вложенных `q` → 28 `save()`, затем 28 `Q` → 28 `restore()` без паники.
- `Q` при пустом стеке → лог-предупреждение (не паника).
- `set_stroke_rgb(0.5, 1.0, 0.0)` → `stroke_color = Color::RGB(0.5, 1.0, 0.0)`.
- `set_font("F1", 12.0)` → `font_name = Some("F1")`, `font_size = Some(12.0)`.

---

### Задача 3: Структуры элементов (`pdf_core/src/elements/text.rs`, `path.rs`, `image.rs`)

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `pdf_core/src/elements/text.rs` (переписать)
- `pdf_core/src/elements/path.rs` (переписать)
- `pdf_core/src/elements/image.rs` (переписать)
- `pdf_core/src/elements/mod.rs` (обновить)

**Описание:**
Заполнить структуры данных для извлечённых элементов согласно [модели данных](../project/models/pdf-document.md) и [API-спеке](../project/api/parser-api.md).

#### text.rs:

```rust
#[derive(Debug, Clone)]
pub struct TextElement {
    pub text: String,               // извлечённый текст
    pub font_name: Option<String>,  // имя шрифта (из Tf)
    pub font_size: f64,             // размер шрифта (из Tf), по умолчанию 0.0
    pub color: (f64, f64, f64),     // RGB цвет текста (0..1)
    pub matrix: [f64; 6],           // матрица трансформации текста (Tm)
    pub bbox: (f64, f64, f64, f64), // границы текста (x0, y0, x1, y1) в координатах страницы
    pub position: (f64, f64),       // позиция начала текста (x, y) в координатах страницы
}
```

#### path.rs:

```rust
#[derive(Debug, Clone)]
pub enum PathType {
    Fill,              // f, F
    Stroke,            // S
    FillStroke,        // B, B*
    Clip,              // W, W*
    NoOp,              // n
}

#[derive(Debug, Clone)]
pub struct PathElement {
    pub path_type: PathType,
    pub fill_color: (f64, f64, f64),     // RGB (0..1)
    pub stroke_color: (f64, f64, f64),   // RGB (0..1)
    pub line_width: f64,
    pub line_cap: u8,
    pub line_join: u8,
    pub segments: Vec<PathSegment>,
    pub bbox: (f64, f64, f64, f64),      // границы
}

#[derive(Debug, Clone)]
pub struct PathSegment {
    pub cmd: char,                        // 'M', 'L', 'C', 'Z', 'R'
    pub points: Vec<(f64, f64)>,
}
```

#### image.rs:

```rust
#[derive(Debug, Clone)]
pub struct ImageElement {
    pub image_data: Vec<u8>,              // декодированные данные изображения
    pub width: u32,                       // ширина в пикселях
    pub height: u32,                      // высота в пикселях
    pub bits_per_component: u8,           // бит на компонент (1, 2, 4, 8)
    pub color_space: String,              // DeviceRGB, DeviceGray, DeviceCMYK
    pub filter: String,                   // DCTDecode, FlateDecode, etc.
    pub ctm: [f64; 6],                    // CTM на момент Do
    pub bbox: (f64, f64, f64, f64),       // позиция на странице
}
```

#### `mod.rs` — общий ре-экспорт и перечисление типов элементов:

```rust
pub mod image;
pub mod operations;
pub mod path;
pub mod text;
pub mod graphics_state;
pub mod extractor;

#[derive(Debug, Clone)]
pub enum PageElement {
    Text(TextElement),
    Path(PathElement),
    Image(ImageElement),
}
```

---

### Задача 4: Экстрактор элементов (`pdf_core/src/elements/extractor.rs`)

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `pdf_core/src/elements/extractor.rs` (новый)
- `pdf_core/src/elements/mod.rs` (обновить)
- `pdf_core/src/page.rs` (обновить — добавить метод `extract_elements()`)

**Описание:**
Главный обработчик, связывающий токенизатор, graphics state machine и результирующие элементы. Проходит по `Vec<Operation>`, обновляет состояние и аккумулирует `PageElement`-ы.

#### Основная функция:

```rust
pub fn extract_elements(
    operations: &[Operation],
    resources: Option<&PdfDict>,
    xref: &XRefTable,
    media_box: &Rect,
) -> Result<Vec<PageElement>, PdfError>;
```

#### Алгоритм обработки операторов:

**Graphics state (q/Q/cm):**
- `q` → `state.save()`
- `Q` → проверить: если есть незавершённый путь → emit path element, затем `state.restore()`
- `cm a b c d e f` → `state.apply_cm(a, b, c, d, e, f)`

**Color (G/g/RG/rg/K/k):**
- `G gray` → `state.set_stroke_gray(gray)`
- `g gray` → `state.set_fill_gray(gray)`
- `RG r g b` → `state.set_stroke_rgb(r, g, b)`
- `rg r g b` → `state.set_fill_rgb(r, g, b)`
- `K c m y k` → `state.set_stroke_cmyk(c, m, y, k)`
- `k c m y k` → `state.set_fill_cmyk(c, m, y, k)`

**Text (BT/ET/Tf/Td/TD/Tm/T*/Tj/TJ/'/"):**
- `BT` — начало текстового блока: инициализировать Tm и Tlm = единичная матрица
- `ET` — конец текстового блока
- `Tf font size` → `state.set_font(font, size)`
- `Td tx ty` → `state.translate_text(tx, ty)`
- `TD tx ty` → `state.set_text_leading(-ty)`, затем `state.translate_text(tx, ty)`
- `Tm a b c d e f` → `state.set_text_matrix(a, b, c, d, e, f)`
- `T*` → `state.next_line()`
- **`Tj string`** → **emit TextElement**: вычислить позицию через Tm, создать элемент с текстом и текущими font/font_size/color
- **`TJ array`** → **emit TextElement** для каждого строкового элемента массива (числа = смещения между глифами, -number/1000 * font_size * horizontal_scaling = tx). Строки конкатенируются с учётом смещений.
- `'` → `T*` + `Tj`
- `"` → `Tw` + `Tc` + `'`

**Path (m/l/c/v/y/h/re + painters S/s/f/F/B/b/n/W):**
- `m x y` → `state.move_to(x, y)`
- `l x y` → `state.line_to(x, y)`
- `c x1 y1 x2 y2 x3 y3` → `state.curve_to(x1, y1, x2, y2, x3, y3)`
- `v x2 y2 x3 y3` → curve_to(current_point, x2, y2, x3, y3)
- `y x1 y1 x3 y3` → curve_to(x1, y1, x3, y3, x3, y3)
- `h` → `state.close_path()`
- `re x y w h` → `state.rectangle(x, y, w, h)`
- **Painting operators (S/s/f/F/B/B*/b/b*/n/W/W*)** → собрать текущие сегменты в PathElement, определить `path_type` по оператору, взять цвета/line_width из state, очистить path_segments.

**Image (Do):**
- `Do name` → разрешить имя в ресурсах страницы (`/XObject` dict), загрузить image stream (словарь+данные), декодировать → **emit ImageElement**.

**Критерии:**
- Текст из `(Hello) Tj` → `TextElement { text: "Hello", ... }`.
- Массив из `[(Hel) -250 (lo)] TJ` → `TextElement { text: "Hello", ... }` (слова склеены с учётом kerning-смещения).
- Прямоугольник `0 0 100 100 re f` → PathElement с path_type=Fill и 4 сегментами (M, L, L, Z).
- `Do /Im1` с валидным XObject → ImageElement с декодированными данными.
- `Do /MissingImage` → пропускается, не падает.
- `TJ` с массивом чисел без строк → emit-ится без текста (или пропускается).

---

### Задача 5: Разрешение ресурсов — изображения XObject (`pdf_core/src/elements/extractor.rs` — часть задачи 4, или отдельный модуль)

**Исполнитель:** coder  
**Приоритет:** medium  
**Файлы:**
- `pdf_core/src/elements/extractor.rs` (расширить)

**Описание:**
Реализовать логику разрешения Image XObjects из ресурсов страницы:

1. При встрече `Do name`:
   - Запросить `resources`: `resources.get_dict("XObject")?.get(name)`
   - Это должен быть Stream с dict, содержащим:
     - `/Type` = `/XObject`
     - `/Subtype` = `/Image`
     - `/Width` = int
     - `/Height` = int
     - `/BitsPerComponent` = int (по умолчанию 8)
     - `/ColorSpace` = `/DeviceRGB`, `/DeviceGray`, `/DeviceCMYK` (или Name)
     - `/Filter` = `/DCTDecode`, `/FlateDecode`, etc.

2. Декодировать данные изображения через `PdfStream::ensure_decoded()`.

3. Построить `ImageElement` с позицией, вычисленной через CTM:
   - По умолчанию изображение рисуется в прямоугольнике (0, 0, 1, 1) в пользовательском пространстве → умножить на CTM → bbox.

**Критерии:**
- JPEG-изображение (`/DCTDecode`) → `ImageElement.image_data` содержит сырые JPEG-байты.
- Flate-сжатое изображение → декомпрессированные raw-данные пикселей.
- XObject без `/Subtype` `/Image` → пропускается (Form XObject или другой тип).
- XObject с `/SMask` → пропускаем маску, берём только основные данные.

---

### Задача 6: Python-биндинги для элементов (`python/src/lib.rs` — расширение)

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `python/src/lib.rs` (расширить)
- `pdf_core/src/page.rs` (добавить методы доступа к content stream)

**Описание:**
Добавить PyO3-экспорт для извлечённых элементов.

#### PyO3-классы:

```python
# Перечисления
ElementType.TEXT    # = 1
ElementType.PATH    # = 2
ElementType.IMAGE   # = 3

PathType.FILL       # = 1
PathType.STROKE     # = 2
PathType.FILL_STROKE # = 3
PathType.CLIP       # = 4
PathType.NO_OP      # = 5

# Классы
class TextElement:
    element_type: ElementType   # = TEXT
    text: str
    font_name: str | None
    font_size: float
    color: tuple[float, float, float]  # 3 × RGB
    position: tuple[float, float]      # (x, y)
    matrix: tuple[float, ...]          # 6 чисел
    bbox: tuple[float, float, float, float]

class PathElement:
    element_type: ElementType   # = PATH
    path_type: PathType
    fill_color: tuple[float, float, float]
    stroke_color: tuple[float, float, float]
    line_width: float
    points: list[tuple[float, float]]     # все точки пути (плоский список)
    commands: list[str]                   # команды пути ('M', 'L', 'C', 'Z', 'R')
    bbox: tuple[float, float, float, float]

class ImageElement:
    element_type: ElementType   # = IMAGE
    image_data: bytes
    width: int
    height: int
    color_space: str            # "DeviceRGB", "DeviceGray", "DeviceCMYK"
    ctm: tuple[float, ...]      # 6 чисел
    bbox: tuple[float, float, float, float]
```

#### Методы на `PyPage`:

```rust
#[pymethods]
impl PyPage {
    // ... существующие поля ...

    fn elements(&self) -> Vec<PyPageElement>;  // все элементы
    fn text(&self) -> Vec<PyTextElement>;      // только текст
    fn paths(&self) -> Vec<PyPathElement>;      // только пути
    fn images(&self) -> Vec<PyImageElement>;    // только изображения
    fn content_stream(&self) -> Option<PyContentStream>;
}
```

#### PyO3-реализация:

Для `PyPage` потребуется доступ к `Document` для разрешения ресурсов и xref. Решение: `PyPage` хранит `Arc<Document>` или ссылку на `Document` для get_object().

Фактически, архитектура `PyPage` изменится:

```rust
#[pyclass(name = "Page")]
struct PyPage {
    // page data
    number: u32,
    media_box: (f64, f64, f64, f64),
    rotation: u16,
    width: f64,
    height: f64,
    // handle to resolve resources
    doc: Document,                  // Document должен быть Clone или Arc
    page_index: usize,
}
```

**Альтернатива:** вынести элементы в отдельный `ElementExtractor`, который принимает `&Document` и `page_index` как аргумент.

#### PyPageElement — tagged union в Python:

```rust
#[pyclass(name = "PageElement")]
struct PyPageElement {
    #[pyo3(get)]
    element_type: u8,              // 1=TEXT, 2=PATH, 3=IMAGE
    #[pyo3(get)]
    bbox: (f64, f64, f64, f64),

    // text fields
    text: Option<String>,
    font_name: Option<String>,
    font_size: Option<f64>,
    color: Option<(f64, f64, f64)>,
    position: Option<(f64, f64)>,
    matrix: Option<(f64, f64, f64, f64, f64, f64)>,

    // path fields
    path_type: Option<u8>,
    fill_color: Option<(f64, f64, f64)>,
    stroke_color: Option<(f64, f64, f64)>,
    line_width: Option<f64>,
    points: Option<Vec<(f64, f64)>>,
    commands: Option<Vec<String>>,

    // image fields
    image_data: Option<Py<PyBytes>>,
    img_width: Option<u32>,
    img_height: Option<u32>,
    color_space: Option<String>,
    img_ctm: Option<(f64, f64, f64, f64, f64, f64)>,
}
```

**Критерии:**
- `page.elements()` возвращает список PyPageElement, каждый с правильным `element_type`.
- `page.text()` возвращает только элементы с `element_type == 1`.
- `pyo3::types::PyBytes` используется для image_data (zero-copy).
- Пустая страница → все методы возвращают пустые списки.

---

### Задача 7: Демо-скрипт `demo/demo_elements.py`

**Исполнитель:** coder  
**Приоритет:** medium  
**Файлы:**
- `demo/demo_elements.py` (новый)

**Описание:**
Скрипт, демонстрирующий извлечение элементов из PDF:

```python
"""Demo: extract text, paths, and images from a PDF page."""
import sys
from pager_pdf_parser import Document, ElementType, PathType

def main():
    path = sys.argv[1] if len(sys.argv) > 1 else "tests/fixtures/simple.pdf"
    doc = Document.parse(path)
    print(f"PDF: {path}")
    print(f"Pages: {doc.num_pages}")

    for page in doc.pages():
        print(f"\n--- Page {page.number} ---")
        print(f"  MediaBox: {page.media_box}")

        elements = page.elements()

        texts = [e for e in elements if e.element_type == ElementType.TEXT]
        paths = [e for e in elements if e.element_type == ElementType.PATH]
        images = [e for e in elements if e.element_type == ElementType.IMAGE]

        print(f"  Text elements: {len(texts)}")
        for t in texts:
            print(f"    [{t.font_name or '?'}] size={t.font_size:.1f} @ ({t.position[0]:.1f}, {t.position[1]:.1f}) \"{t.text[:50]}\"")

        print(f"  Path elements: {len(paths)}")
        for p in paths:
            print(f"    type={p.path_type} fill={p.fill_color} stroke={p.stroke_color} segs={len(p.commands)}")

        print(f"  Image elements: {len(images)}")
        for img in images:
            print(f"    {img.color_space} {img.width}x{img.height} bbox={img.bbox} size={len(img.image_data)} bytes")

if __name__ == "__main__":
    main()
```

---

### Задача 8: Тесты и фикстуры

**Исполнитель:** coder  
**Приоритет:** high  
**Файлы:**
- `pdf_core/tests/integration_test.rs` (расширить)
- `tests/fixtures/` — при необходимости (использовать существующий `simple.pdf`)

**Описание:**
Добавить юнит-тесты на токенизатор и экстрактор:

#### Тесты токенизатора (`pdf_core/tests/integration_test.rs`):

```rust
#[test]
fn tokenize_simple_text();
fn tokenize_hex_string();
fn tokenize_nested_array();
fn tokenize_inline_dict();
fn tokenize_real_numbers();
fn tokenize_empty_stream();
```

#### Тесты экстрактора:

```rust
#[test]
fn extract_text_from_simple_pdf();    // парсим simple.pdf, проверяем что elements есть
fn extract_no_elements_on_empty_page(); // пустой content stream → vec![]
```

#### Интеграционные тесты (Python):

```python
def test_page_elements():
    """simple.pdf — проверяем что elements возвращает список (возможно пустой)"""
    doc = Document.parse("tests/fixtures/simple.pdf")
    page = doc.pages()[0]
    elems = page.elements()
    assert isinstance(elems, list)

def test_element_types():
    """Все элементы в списке имеют element_type 1, 2, или 3"""
    doc = Document.parse("tests/fixtures/simple.pdf")
    for page in doc.pages():
        for elem in page.elements():
            assert elem.element_type in (ElementType.TEXT, ElementType.PATH, ElementType.IMAGE)
```

**Критерии:**
- Все юнит-тесты токенизатора проходят.
- Интеграционные тесты на `simple.pdf` проходят (хотя бы один тест на elements).

---

## Волны исполнения

### Wave 1 (параллельно — независимые компоненты)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **1** | `pdf_core/src/elements/operations.rs` + `mod.rs` | Токенизатор content stream |
| **2** | `pdf_core/src/elements/graphics_state.rs` + `mod.rs` | Graphics state machine |
| **3** | `pdf_core/src/elements/text.rs`, `path.rs`, `image.rs` + `mod.rs` | Структуры элементов |

### Wave 2 (последовательно — зависит от Wave 1)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **4** | `pdf_core/src/elements/extractor.rs` + `pdf_core/src/page.rs` | Экстрактор: связывает токенизатор, state, и элементы |
| **5** | `pdf_core/src/elements/extractor.rs` (расширение) | Разрешение Image XObjects |

*Задачи 4 и 5 выполняются в одном файле — задача 5 это расширение задачи 4.*

### Wave 3 (зависит от Wave 2)

| Задача | Файлы | Описание |
|--------|-------|----------|
| **6** | `python/src/lib.rs` + `pdf_core/src/page.rs` | Python-биндинги для элементов |
| **7** | `demo/demo_elements.py` | Демо-скрипт |
| **8** | `pdf_core/tests/integration_test.rs`, `tests/` | Тесты |

*Задачи 6, 7, 8 могут выполняться параллельно после Wave 2, но задача 7 логически связана с задачей 6 (одинаковые структуры).*

**Рекомендация:** объединить задачи 6+7 в одну задачу для coder'а (чтобы не было конфликтов в `lib.rs`), задачу 8 — отдельно.

## Риски

| Риск | Вероятность | Влияние | Смягчение |
|------|-------------|---------|-----------|
| Сложность парсинга content stream (escape-последовательности, binary strings, вложенные массивы/словари) | Средняя | Высокое | Покрыть unit-тестами все edge cases токенизатора |
| Некорректная обработка CTM для текста (текст в неправильных координатах) | Средняя | Среднее | Сверять с эталонным рендерингом (pdfplumber или вручную) |
| Изображения в нестандартных цветовых пространствах (ICCBased, Indexed, Pattern) | Средняя | Низкое | Начать с DeviceRGB/DeviceGray/DeviceCMYK; остальные — Unsupported |
| PDF-файлы с Form XObjects (вложенные content streams через Do) | Высокая | Среднее | Пропускать Form XObjects на этом этапе, добавить поддержку на Этапе 06 |
| Inline images (`BI ... ID ... EI`) | Средняя | Низкое | Пропускать inline images на этом этапе, документировать ограничение |
| `pdf_syntax` не даёт доступ к ресурсам страницы напрямую | Низкая | Высокое | Использовать низкоуровневый доступ через page-dict + get_object() |
| Несовместимость с `pyo3 0.26` при передачи сложных структур (nested tuples, Option) | Низкая | Среднее | Проверить сборку после каждого изменения `python/src/lib.rs` |

## Ограничения текущего этапа (out of scope)

- **Form XObjects** — вложенные content streams через `Do` пропускаются (только Image XObjects разрешаются сейчас).
- **Inline images** (`BI`/`ID`/`EI`) — не парсятся.
- **Текст с кодировками** — предполагается, что текст в шрифте с однобайтовой кодировкой (WinAnsiEncoding или MacRomanEncoding). CMap/ToUnicode — на Этапе 06.
- **Шрифтовые глифы (Type3)** — не поддерживаются.
- **Паттерны и shading** — не поддерживаются.
- **Transparency groups** — не обрабатываются.
- **Annotations и form fields** — не извлекаются.

## Примечания

- Токенизатор — самый критичный компонент. PDF content stream — это постфиксная нотация с операторами, где операнды — числа, имена, строки, массивы, словари. Нельзя использовать naive split по пробелам: строки и массивы могут содержать пробелы.
- Graphics state stack следует модели PDF Reference 1.7 (Section 4.3). Глубина стека обычно ≤ 28, но PDF не ограничивает её жёстко.
- TextMatrix (Tm) ≠ CTM. Tm задаётся оператором `Tm`, но фактическая позиция текста вычисляется как `[Tx, Ty, 1] = [0, 0, 1] × Tm × CTM` (в координатах страницы).
- Для bbox текста можно использовать упрощённую оценку: `width ≈ text.len() * font_size * 0.6`, `height ≈ font_size`.
- `PdfStream` уже умеет декомпрессировать FlateDecode — нужно проверить, работают ли другие фильтры (DCTDecode для JPEG не требует декомпрессии — данные уже готовы).
