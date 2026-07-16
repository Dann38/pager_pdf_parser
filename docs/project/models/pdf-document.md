# Модель данных: PDF Document (сквозная сущность)

**Версия:** 1.0
**Дата:** 2026-07-16
**Связанные ADR:** ADR-00001

---

## Доменная модель PDF

PDF-документ на низком уровне состоит из следующих базовых элементов:

### 1. Document (корневая сущность)

```
Document
├── header: PDFHeader          # %PDF-1.x
├── body: List[IndirectObject] # Объекты документа (1, 2, 3...)
├── xref: XRefTable            # Таблица кросс-ссылок
├── trailer: Trailer           # Trailer dictionary
└── pages: List[Page]          # Страницы (ленивая загрузка)
```

### 2. IndirectObject

```
IndirectObject
├── id: int                    # Номер объекта (1-based)
├── generation: int            # Номер поколения
├── value: Primitive           # Значение объекта (строка, число, словарь, поток...)
└── byte_offset: int           # Смещение в файле (из xref)
```

### 3. Primitive (типы значений PDF)

```
Primitive = Null | Bool | Int | Float | Name | String | Array | Dict | Stream | Ref
```

| Тип | Python-аналог | Описание |
|-----|--------------|----------|
| `Null` | `None` | Нулевое значение |
| `Bool` | `bool` | Логическое значение |
| `Int` | `int` | Целое число |
| `Float` | `float` | Число с плавающей точкой |
| `Name` | `str` (с префиксом `/`) | Именованный идентификатор |
| `String` | `bytes` / `str` | Строка (бинарная или текстовая) |
| `Array` | `list` | Массив примитивов |
| `Dict` | `dict[Name, Primitive]` | Словарь (ключи — имена) |
| `Stream` | `Stream(dict, bytes)` | Поток данных (словарь + бинарные данные) |
| `Ref` | `Ref(id, gen)` | Косвенная ссылка на объект |

### 4. Page (страница документа)

```
Page
├── number: int                # Номер страницы (1-based)
├── media_box: Rect            # Размер страницы
├── contents: List[ContentStream]  # Потоки контента (ленивая загрузка)
├── resources: Resources       # Ресурсы страницы (шрифты, изображения)
└── annotations: List[Annotation]  # Аннотации
```

### 5. Content Stream (поток контента страницы)

```
ContentStream
├── raw: bytes                 # Сырые данные потока
└── operations: List[Operation]  # Распарсенные операции (лениво)

Operation
├── operator: str              # Имя оператора (Tj, BT, ET, cm, q, Q...)
└── operands: List[Primitive]  # Операнды операции
```

### 6. Базовые элементы контента (извлекаемые для визуализации)

```
TextElement                    # Текстовый блок
├── text: str                  # Текст
├── font: str                  # Имя шрифта
├── font_size: float           # Размер шрифта
├── matrix: TransformMatrix    # Матрица трансформации
└── bbox: Rect                 # Границы

PathElement                    # Векторный путь
├── path_type: str             # Тип пути (fill, stroke, clip)
├── color: Color               # Цвет
├── points: List[Point]        # Точки пути
├── line_width: float          # Толщина линии
└── bbox: Rect                 # Границы

ImageElement                   # Изображение
├── image_data: bytes          # Бинарные данные
├── width: int                 # Ширина
├── height: int                # Высота
├── color_space: str           # Цветовое пространство
├── matrix: TransformMatrix    # Матрица трансформации
└── bbox: Rect                 # Границы
```

## Представление в Python и Rust

### Python (внешний слой, matplotlib)

```python
from pager_pdf_parser import Document, Page

doc = Document.parse("file.pdf")
page: Page = doc.pages[0]

# Получение базовых элементов
for elem in page.elements():
    if elem.type == ElementType.TEXT:
        print(f"Text: {elem.text}")
    elif elem.type == ElementType.PATH:
        draw_path(elem.points)
    elif elem.type == ElementType.IMAGE:
        show_image(elem.image_data)
```

### Rust (внутренний слой, ядро парсинга)

```rust
pub struct Document {
    header: PdfHeader,
    objects: Vec<IndirectObject>,
    xref: XRefTable,
    trailer: TrailerDict,
    pages: Vec<Page>,
}

impl Document {
    pub fn parse(data: &[u8]) -> Result<Self, ParseError> { ... }
    pub fn pages(&self) -> &[Page] { ... }
}
```

## Контракт между Rust и Python

PyO3-обёртка предоставляет:
- **Immutable read-only доступ** к данным парсинга
- **Python-native типы** там, где это возможно (str вместо Name, int вместо Int)
- **Ленивую загрузку** — страницы и content streams не парсятся до первого запроса
- **Zero-copy slices** — бинарные данные не копируются при передаче в Python

## Связи с другими спецификациями

- **API-спека:** `docs/project/api/parser-api.md` — описание Python-интерфейса
- **ADR-00002:** выбор базового PDF-крейта
- **Визуализация:** `docs/project/flows/visualization-flow.md` — как элементы используются matplotlib
