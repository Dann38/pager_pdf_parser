use crate::error::PdfError;
use crate::objects::dict::PdfDict;
use crate::objects::reference::PdfRef;
use crate::objects::stream::PdfStream;
use pdf_syntax::object::{MaybeRef, Number};
use pdf_syntax::xref::XRef;

#[derive(Debug, Clone)]
pub enum Primitive {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    Name(String),
    String(Vec<u8>),
    Array(Vec<Primitive>),
    Dict(PdfDict),
    Stream(PdfStream),
    Ref(PdfRef),
}

pub fn convert_object(obj: pdf_syntax::object::Object<'_>, xref: &XRef) -> Result<Primitive, PdfError> {
    match obj {
        pdf_syntax::object::Object::Null(_) => Ok(Primitive::Null),
        pdf_syntax::object::Object::Boolean(b) => Ok(Primitive::Bool(b)),
        pdf_syntax::object::Object::Number(n) => convert_number(n),
        pdf_syntax::object::Object::String(s) => Ok(Primitive::String(s.as_bytes().to_vec())),
        pdf_syntax::object::Object::Name(n) => Ok(Primitive::Name(n.as_str().to_string())),
        pdf_syntax::object::Object::Dict(d) => convert_dict(d, xref),
        pdf_syntax::object::Object::Array(a) => convert_array(a, xref),
        pdf_syntax::object::Object::Stream(s) => convert_stream(s, xref),
    }
}

pub fn resolve_maybe_ref<'a>(
    maybe_ref: MaybeRef<pdf_syntax::object::Object<'a>>,
    xref: &'a XRef,
) -> Result<Option<pdf_syntax::object::Object<'a>>, PdfError> {
    match maybe_ref {
        MaybeRef::NotRef(obj) => Ok(Some(obj)),
        MaybeRef::Ref(obj_ref) => {
            let id = pdf_syntax::object::ObjectIdentifier::from(obj_ref);
            xref.get::<pdf_syntax::object::Object>(id)
                .map(Some)
                .ok_or(PdfError::ObjectNotFound(obj_ref.obj_number, obj_ref.gen_number))
        }
    }
}

fn convert_number(n: Number) -> Result<Primitive, PdfError> {
    if n.is_real() {
        Ok(Primitive::Float(n.as_f64()))
    } else {
        Ok(Primitive::Integer(n.as_i64()))
    }
}

fn convert_dict(
    dict: pdf_syntax::object::Dict<'_>,
    xref: &XRef,
) -> Result<Primitive, PdfError> {
    let mut entries = Vec::new();
    for (name, maybe_ref) in dict.entries() {
        let key = name.as_str().to_string();
        let value = match maybe_ref {
            MaybeRef::NotRef(obj) => convert_object(obj, xref)?,
            MaybeRef::Ref(obj_ref) => Primitive::Ref(PdfRef::from(obj_ref)),
        };
        entries.push((key, value));
    }
    Ok(Primitive::Dict(PdfDict::new(entries)))
}

fn convert_array(
    array: pdf_syntax::object::Array<'_>,
    xref: &XRef,
) -> Result<Primitive, PdfError> {
    let mut items = Vec::new();
    for maybe_ref in array.raw_iter() {
        let value = match maybe_ref {
            MaybeRef::NotRef(obj) => convert_object(obj, xref)?,
            MaybeRef::Ref(obj_ref) => Primitive::Ref(PdfRef::from(obj_ref)),
        };
        items.push(value);
    }
    Ok(Primitive::Array(items))
}

fn convert_stream(
    stream: pdf_syntax::object::Stream<'_>,
    xref: &XRef,
) -> Result<Primitive, PdfError> {
    let dict = stream.dict().clone();
    let dict = if let Primitive::Dict(d) = convert_dict(dict, xref)? {
        d
    } else {
        return Err(PdfError::InvalidFormat("stream dict is not a dict".into()));
    };

    let raw_data = stream.raw_data();
    let data = raw_data.to_vec();

    Ok(Primitive::Stream(PdfStream::new(dict, data, None)))
}
