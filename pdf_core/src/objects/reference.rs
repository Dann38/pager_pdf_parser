#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PdfRef {
    pub id: i32,
    pub generation: i32,
}

impl PdfRef {
    pub fn new(id: i32, generation: i32) -> Self {
        Self { id, generation }
    }
}

impl From<pdf_syntax::object::ObjRef> for PdfRef {
    fn from(r: pdf_syntax::object::ObjRef) -> Self {
        Self {
            id: r.obj_number,
            generation: r.gen_number,
        }
    }
}

impl From<pdf_syntax::object::ObjectIdentifier> for PdfRef {
    fn from(id: pdf_syntax::object::ObjectIdentifier) -> Self {
        Self {
            id: id.obj_number,
            generation: id.gen_number,
        }
    }
}

impl From<PdfRef> for pdf_syntax::object::ObjectIdentifier {
    fn from(r: PdfRef) -> Self {
        pdf_syntax::object::ObjectIdentifier::new(r.id, r.generation)
    }
}
