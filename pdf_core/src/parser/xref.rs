use crate::error::PdfError;
use crate::objects::primitives::{convert_object, Primitive};
use crate::objects::reference::PdfRef;
use pdf_syntax::xref::XRef;

#[derive(Debug, Clone)]
pub struct XRefTable {
    pub(crate) inner: XRef,
}

impl XRefTable {
    pub fn new(inner: XRef) -> Self {
        Self { inner }
    }

    pub fn root_id(&self) -> PdfRef {
        PdfRef::from(self.inner.root_id())
    }

    pub fn get_object(&self, r#ref: PdfRef) -> Result<Primitive, PdfError> {
        let id: pdf_syntax::object::ObjectIdentifier = r#ref.into();
        let obj = self
            .inner
            .get::<pdf_syntax::object::Object>(id)
            .ok_or(PdfError::ObjectNotFound(r#ref.id, r#ref.generation))?;
        convert_object(obj, &self.inner)
    }

    pub fn has_optional_content(&self) -> bool {
        self.inner.has_optional_content_groups()
    }
}
