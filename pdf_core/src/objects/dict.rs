use crate::objects::primitives::Primitive;

#[derive(Debug, Clone)]
pub struct PdfDict {
    pub(crate) entries: Vec<(String, Primitive)>,
}

impl PdfDict {
    pub fn new(entries: Vec<(String, Primitive)>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &[(String, Primitive)] {
        &self.entries
    }

    pub fn get(&self, key: &str) -> Option<&Primitive> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_name(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Primitive::Name(name)) => Some(name.as_str()),
            _ => None,
        }
    }

    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.get(key) {
            Some(Primitive::Integer(i)) => Some(*i),
            _ => None,
        }
    }

    pub fn get_dict(&self, key: &str) -> Option<&PdfDict> {
        match self.get(key) {
            Some(Primitive::Dict(d)) => Some(d),
            _ => None,
        }
    }

    pub fn get_array(&self, key: &str) -> Option<&[Primitive]> {
        match self.get(key) {
            Some(Primitive::Array(a)) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn get_ref(&self, key: &str) -> Option<&crate::objects::reference::PdfRef> {
        match self.get(key) {
            Some(Primitive::Ref(r)) => Some(r),
            _ => None,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }
}
