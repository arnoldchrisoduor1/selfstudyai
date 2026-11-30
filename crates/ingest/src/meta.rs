use lopdf::Document;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentMeta {
    pub page_count: Option<i32>,
    pub author: Option<String>,
}

pub fn document_meta(bytes: &[u8], file_name: &str) -> DocumentMeta {
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".pdf") {
        return pdf_meta(bytes);
    }
    if lower.ends_with(".epub") {
        return epub_meta(bytes);
    }
    DocumentMeta {
        page_count: None,
        author: None,
    }
}

fn nonempty(value: Option<String>) -> Option<String> {
    value.and_then(|text| {
        let trimmed = text.trim().to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

fn pdf_meta(bytes: &[u8]) -> DocumentMeta {
    let Ok(doc) = Document::load_mem(bytes) else {
        return DocumentMeta {
            page_count: None,
            author: None,
        };
    };
    let pages = i32::try_from(doc.get_pages().len()).ok();
    let author = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|info| info.as_reference().ok())
        .and_then(|id| doc.get_dictionary(id).ok())
        .and_then(|dict| dict.get(b"Author").ok())
        .and_then(|value| match value {
            lopdf::Object::String(bytes, _) => String::from_utf8(bytes.clone()).ok(),
            lopdf::Object::Name(name) => Some(String::from_utf8_lossy(name).into_owned()),
            _ => None,
        });
    DocumentMeta {
        page_count: pages.filter(|count| *count > 0),
        author: nonempty(author),
    }
}

fn epub_meta(bytes: &[u8]) -> DocumentMeta {
    let Ok(doc) = epub::doc::EpubDoc::from_reader(std::io::Cursor::new(bytes.to_vec())) else {
        return DocumentMeta {
            page_count: None,
            author: None,
        };
    };
    let page_count = i32::try_from(doc.spine.len()).ok().filter(|count| *count > 0);
    let author = doc.mdata("creator").map(|item| item.value.clone());
    DocumentMeta {
        page_count,
        author: nonempty(author),
    }
}
