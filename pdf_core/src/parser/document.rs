use crate::elements::extractor::extract_elements;
use crate::elements::operations::tokenize;
use crate::elements::PageElement;
use crate::error::PdfError;
use crate::objects::dict::PdfDict;
use crate::objects::primitives::{convert_object, Primitive};
use crate::objects::reference::PdfRef;
use crate::page::Page;
use crate::page::Rect;
use crate::parser::xref::XRefTable;

pub struct Document {
    pdf: pdf_syntax::Pdf,
    pages: Vec<Page>,
    trailer: PdfDict,
    xref: XRefTable,
}

impl Document {
    pub fn parse(data: Vec<u8>) -> Result<Self, PdfError> {
        let pdf = pdf_syntax::Pdf::new(data)?;
        let xref_inner = pdf.xref().clone();
        let xref = XRefTable::new(xref_inner);

        let pages = Self::load_pages(&pdf)?;
        let trailer = Self::load_trailer(xref.inner())?;

        Ok(Self {
            pdf,
            pages,
            trailer,
            xref,
        })
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn xref(&self) -> &XRefTable {
        &self.xref
    }

    pub fn trailer(&self) -> &PdfDict {
        &self.trailer
    }

    pub fn metadata(&self) -> Option<&PdfDict> {
        self.trailer.get_dict("Metadata")
    }

    pub fn version(&self) -> String {
        let version = self.pdf.version();
        match version {
            pdf_syntax::PdfVersion::Pdf10 => "1.0",
            pdf_syntax::PdfVersion::Pdf11 => "1.1",
            pdf_syntax::PdfVersion::Pdf12 => "1.2",
            pdf_syntax::PdfVersion::Pdf13 => "1.3",
            pdf_syntax::PdfVersion::Pdf14 => "1.4",
            pdf_syntax::PdfVersion::Pdf15 => "1.5",
            pdf_syntax::PdfVersion::Pdf16 => "1.6",
            pdf_syntax::PdfVersion::Pdf17 => "1.7",
            pdf_syntax::PdfVersion::Pdf20 => "2.0",
        }
        .to_string()
    }

    pub fn num_pages(&self) -> usize {
        self.pages.len()
    }

    /// Returns `true` if the document is encrypted (trailer contains `/Encrypt`).
    pub fn is_encrypted(&self) -> bool {
        self.trailer.get("Encrypt").is_some()
    }

    pub fn get_object(&self, id: i32, gen: i32) -> Result<Primitive, PdfError> {
        self.xref.get_object(PdfRef::new(id, gen))
    }

    /// Extract all `PageElement` values from a specific page.
    ///
    /// Tokenizes the page's content stream and runs the full graphics-state
    /// interpreter to produce text, path, and image elements.
    pub fn extract_page_elements(&self, page_index: usize) -> Result<Vec<PageElement>, PdfError> {
        let page = self.pages.get(page_index).ok_or_else(|| {
            PdfError::Other(format!(
                "page index {} out of bounds ({} pages)",
                page_index,
                self.pages.len()
            ))
        })?;

        let contents = page.contents.as_deref().unwrap_or(&[]);
        let operations = tokenize(contents)?;
        let resources = page.resources.as_ref();

        extract_elements(&operations, resources, &self.xref, &page.media_box)
    }

    fn load_pages(pdf: &pdf_syntax::Pdf) -> Result<Vec<Page>, PdfError> {
        let pdf_pages = pdf.pages();
        let xref = pdf.xref();
        let mut pages = Vec::with_capacity(pdf_pages.len());

        for (i, pdf_page) in pdf_pages.iter().enumerate() {
            let media_box = pdf_page.media_box();
            let crop_box = pdf_page.crop_box();
            let rotation = pdf_page.rotation();

            let media_box_rect = Rect {
                x0: media_box.x0,
                y0: media_box.y0,
                x1: media_box.x1,
                y1: media_box.y1,
            };

            let crop_box_rect = if crop_box.x0 != 0.0
                || crop_box.y0 != 0.0
                || crop_box.x1 != 0.0
                || crop_box.y1 != 0.0
            {
                Some(Rect {
                    x0: crop_box.x0,
                    y0: crop_box.y0,
                    x1: crop_box.x1,
                    y1: crop_box.y1,
                })
            } else {
                None
            };

            let rotation_deg = match rotation {
                pdf_syntax::page::Rotation::None => 0,
                pdf_syntax::page::Rotation::Horizontal => 90,
                pdf_syntax::page::Rotation::Flipped => 180,
                pdf_syntax::page::Rotation::FlippedHorizontal => 270,
            };

            let page_num = (i + 1) as u32;

            // Extract decoded content stream.
            let contents = pdf_page.page_stream().map(|s| s.to_vec());

            // Convert page resources to our PdfDict format.
            let resources = convert_resources(pdf_page.resources(), xref).ok();

            pages.push(Page {
                number: page_num,
                media_box: media_box_rect,
                crop_box: crop_box_rect,
                rotation: rotation_deg,
                resources,
                contents,
            });
        }

        Ok(pages)
    }

    fn load_trailer(xref_inner: &pdf_syntax::xref::XRef) -> Result<PdfDict, PdfError> {
        let root_id = xref_inner.root_id();
        let catalog = xref_inner
            .get::<pdf_syntax::object::Dict>(root_id)
            .ok_or_else(|| {
                PdfError::ObjectNotFound(root_id.obj_number, root_id.gen_number)
            })?;

        convert_dict_from_raw(&catalog, xref_inner)
    }
}

fn convert_dict_from_raw(
    dict: &pdf_syntax::object::Dict<'_>,
    xref: &pdf_syntax::xref::XRef,
) -> Result<PdfDict, PdfError> {
    let mut entries = Vec::new();
    for (name, maybe_ref) in dict.entries() {
        let key = name.as_str().to_string();
        let value = match maybe_ref {
            pdf_syntax::object::MaybeRef::NotRef(obj) => convert_object(obj, xref)?,
            pdf_syntax::object::MaybeRef::Ref(obj_ref) => {
                Primitive::Ref(PdfRef::from(obj_ref))
            }
        };
        entries.push((key, value));
    }
    Ok(PdfDict::new(entries))
}

/// Convert `pdf_syntax::page::Resources` into our `PdfDict` representation.
///
/// Only the sub-dictionaries actually needed by the extractor (XObject and
/// Font) are converted.  Entries stored as indirect references remain as
/// `Primitive::Ref` — the extractor resolves them on demand via the xref
/// table.
fn convert_resources(
    res: &pdf_syntax::page::Resources<'_>,
    xref: &pdf_syntax::xref::XRef,
) -> Result<PdfDict, PdfError> {
    let mut entries: Vec<(String, Primitive)> = Vec::new();

    if !res.x_objects.is_empty() {
        let xobj_dict = convert_dict_from_raw(&res.x_objects, xref)?;
        if !xobj_dict.is_empty() {
            entries.push(("XObject".to_string(), Primitive::Dict(xobj_dict)));
        }
    }

    if !res.fonts.is_empty() {
        let font_dict = convert_dict_from_raw(&res.fonts, xref)?;
        if !font_dict.is_empty() {
            entries.push(("Font".to_string(), Primitive::Dict(font_dict)));
        }
    }

    if !res.ext_g_states.is_empty() {
        let egs_dict = convert_dict_from_raw(&res.ext_g_states, xref)?;
        if !egs_dict.is_empty() {
            entries.push(("ExtGState".to_string(), Primitive::Dict(egs_dict)));
        }
    }

    if !res.color_spaces.is_empty() {
        let cs_dict = convert_dict_from_raw(&res.color_spaces, xref)?;
        if !cs_dict.is_empty() {
            entries.push(("ColorSpace".to_string(), Primitive::Dict(cs_dict)));
        }
    }

    Ok(PdfDict::new(entries))
}

impl XRefTable {
    pub(crate) fn inner(&self) -> &pdf_syntax::xref::XRef {
        &self.inner
    }
}
