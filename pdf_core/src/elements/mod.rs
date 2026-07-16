pub mod extractor;
pub mod graphics_state;
pub mod image;
pub mod operations;
pub mod path;
pub mod text;

pub use extractor::extract_elements;
pub use graphics_state::{Color, GraphicsState, GraphicsStateStack, PathState, TextState};
pub use image::ImageElement;
pub use operations::{Operand, Operation, tokenize};
pub use path::{PathElement, PathSegment, PathType};
pub use text::TextElement;

/// A tagged union of all element types that can be extracted from a PDF page.
///
/// Each variant wraps the corresponding element struct produced during content
/// stream processing.
#[derive(Debug, Clone)]
pub enum PageElement {
    Text(TextElement),
    Path(PathElement),
    Image(ImageElement),
}
