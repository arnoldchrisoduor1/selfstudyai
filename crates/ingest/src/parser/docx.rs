use std::io::{Cursor, Read};

use super::{title_from_file_name, Parser};
use crate::error::IngestError;
use crate::types::ParsedDocument;

pub struct DocxParser;

impl Parser for DocxParser {
    fn supports(&self, file_name: &str) -> bool {
        file_name.to_ascii_lowercase().ends_with(".docx")
    }

    fn parse(&self, bytes: &[u8], file_name: &str) -> Result<ParsedDocument, IngestError> {
        let cursor = Cursor::new(bytes);
        let mut archive = zip::ZipArchive::new(cursor).map_err(|_| IngestError::UnsupportedType)?;
        let mut document = match archive.by_name("word/document.xml") {
            Ok(file) => file,
            Err(_) => return Err(IngestError::UnsupportedType),
        };
        let mut xml = String::new();
        document
            .read_to_string(&mut xml)
            .map_err(|e| IngestError::Parse(e.to_string()))?;
        let text = paragraph_text(&xml);
        if text.trim().is_empty() {
            return Err(IngestError::EmptyDocument);
        }
        let title = title_from_file_name(file_name);
        Ok(super::single_section_topic(title, text, None))
    }
}

fn paragraph_text(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<w:p") {
        rest = &rest[start..];
        let Some(end_rel) = rest.find("</w:p>") else {
            break;
        };
        let paragraph = &rest[..end_rel];
        let mut piece = String::new();
        let mut inner = paragraph;
        while let Some(t_start) = inner.find("<w:t") {
            inner = &inner[t_start..];
            let Some(gt) = inner.find('>') else {
                break;
            };
            inner = &inner[gt + 1..];
            let Some(t_end) = inner.find("</w:t>") else {
                break;
            };
            piece.push_str(&decode_xml(&inner[..t_end]));
            inner = &inner[t_end + "</w:t>".len()..];
        }
        if !piece.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(piece.trim());
        }
        rest = &rest[end_rel + "</w:p>".len()..];
    }
    out
}

fn decode_xml(value: &str) -> String {
    value
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx(xml: &str) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            writer
                .start_file("word/document.xml", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(xml.as_bytes()).unwrap();
            writer.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn reads_paragraph_text_in_order() {
        let bytes = docx(
            r#"<w:document><w:body><w:p><w:r><w:t>Hello</w:t></w:r></w:p><w:p><w:t>World</w:t></w:p></w:body></w:document>"#,
        );
        let doc = DocxParser.parse(&bytes, "notes.docx").unwrap();
        assert_eq!(doc.topics[0].sections[0].text, "Hello\nWorld");
        assert!(crate::parser_for("notes.docx").is_none());
    }

    #[test]
    fn empty_document_and_missing_xml() {
        let empty = docx(r#"<w:document><w:p></w:p></w:document>"#);
        assert_eq!(
            DocxParser.parse(&empty, "empty.docx").unwrap_err().to_string(),
            "empty document"
        );
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            writer
                .start_file("readme.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"no").unwrap();
            writer.finish().unwrap();
        }
        assert_eq!(
            DocxParser
                .parse(&cursor.into_inner(), "bad.docx")
                .unwrap_err()
                .to_string(),
            "unsupported type"
        );
    }
}
