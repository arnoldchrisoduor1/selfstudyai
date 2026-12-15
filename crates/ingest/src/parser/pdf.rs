//! PDF text extraction with PDFium. Image-only pages require OCR.

use super::Parser;
use crate::error::IngestError;
use crate::meta::DocumentMeta;
use crate::types::{ParsedDocument, ParsedSection, ParsedTopic};
use pdfium_render::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

pub struct PdfParser;

struct ExtractedPage {
    text: String,
    margins: [HashSet<String>; 2],
}

// Keep the library alive and serialize complete document lifetimes, not just FFI calls.
static PDFIUM: OnceLock<Result<Mutex<Pdfium>, String>> = OnceLock::new();

fn pdfium() -> Result<MutexGuard<'static, Pdfium>, IngestError> {
    let instance = PDFIUM.get_or_init(|| {
        let bindings = if let Some(path) = std::env::var_os("PDFIUM_LIBRARY_PATH") {
            Pdfium::bind_to_library(PathBuf::from(path))
        } else {
            let executable = std::env::current_exe().map_err(|e| e.to_string())?;
            let directory = executable
                .parent()
                .ok_or("executable directory unavailable")?;
            Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(directory))
                .or_else(|_| {
                    Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(
                        &directory.join("pdfium"),
                    ))
                })
                .or_else(|_| {
                    Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(
                        &PathBuf::from("native").join("pdfium"),
                    ))
                })
                .or_else(|_| Pdfium::bind_to_system_library())
        };
        bindings
            .map(|bindings| Mutex::new(Pdfium::new(bindings)))
            .map_err(|e| {
                format!(
                    "PDFium could not be loaded: {e}. Install PDFium 8179 and set \
                     PDFIUM_LIBRARY_PATH to the library file, then restart the application"
                )
            })
    });
    instance
        .as_ref()
        .map_err(|e| IngestError::Parse(e.clone()))?
        .lock()
        .map_err(|_| {
            IngestError::Parse("PDFium extraction lock poisoned; restart the application".into())
        })
}

impl Parser for PdfParser {
    fn supports(&self, file_name: &str) -> bool {
        file_name.to_ascii_lowercase().ends_with(".pdf")
    }

    fn parse(&self, bytes: &[u8], file_name: &str) -> Result<ParsedDocument, IngestError> {
        self.parse_with_metadata(bytes, file_name)
            .map(|(doc, _)| doc)
    }
}

impl PdfParser {
    pub(crate) fn parse_with_metadata(
        &self,
        bytes: &[u8],
        file_name: &str,
    ) -> Result<(ParsedDocument, DocumentMeta), IngestError> {
        let pdfium = pdfium()?;
        let document = pdfium
            .load_pdf_from_byte_slice(bytes, None)
            .map_err(|e| IngestError::Parse(format!("could not open PDF: {e}")))?;
        let metadata = document.metadata();
        let title = metadata
            .get(PdfDocumentMetadataTagType::Title)
            .map(|tag| tag.value().trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| super::title_from_file_name(file_name));
        let meta = DocumentMeta {
            page_count: Some(document.pages().len()),
            author: metadata
                .get(PdfDocumentMetadataTagType::Author)
                .map(|tag| tag.value().trim().to_owned())
                .filter(|value| !value.is_empty()),
        };
        let mut pages = Vec::with_capacity(document.pages().len() as usize);
        // Index explicitly: a page-loading failure must not silently truncate the book.
        for index in 0..document.pages().len() {
            let page_index = i32::try_from(index).map_err(|_| {
                IngestError::Parse(format!("PDF page index {} out of range", index + 1))
            })?;
            let page = document.pages().get(page_index).map_err(|e| {
                IngestError::Parse(format!("could not load PDF page {}: {e}", index + 1))
            })?;
            let text = page.text().map_err(|e| {
                IngestError::Parse(format!("could not extract PDF page {}: {e}", index + 1))
            })?;
            let height = page.height().value;
            let width = page.width().value;
            let margin = height * 0.05;
            let header = text.inside_rect(PdfRect::new_from_values(
                height - margin,
                0.0,
                height,
                width,
            ));
            let footer = text.inside_rect(PdfRect::new_from_values(0.0, 0.0, margin, width));
            pages.push(ExtractedPage {
                text: text.all().replace("\r\n", "\n").replace('\r', "\n"),
                margins: [header, footer].map(|text| {
                    text.lines()
                        .map(margin_key)
                        .filter(|line| !line.is_empty() && line.len() <= 120)
                        .collect()
                }),
            });
        }
        if pages.iter().all(|page| page.text.trim().is_empty()) {
            return Err(IngestError::NoText);
        }
        strip_repeated_margins(&mut pages);

        let bookmarks = document.bookmarks();
        let mut indices = HashMap::new();
        let mut topics = Vec::new();
        let mut destinations = BTreeMap::new();
        for bookmark in bookmarks.iter() {
            let parent_index = bookmark
                .parent()
                .and_then(|parent| indices.get(&parent).copied());
            let index = topics.len();
            let title = bookmark
                .title()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| "Section".into());
            topics.push(ParsedTopic::new(title, parent_index));
            if let Some(page) = bookmark
                .destination()
                .and_then(|destination| destination.page_index().ok())
                .and_then(|page| usize::try_from(page).ok())
                .filter(|page| *page < pages.len())
            {
                // Same-page headings share one owner rather than duplicating page text.
                destinations.insert(page, index);
            }
            indices.insert(bookmark, index);
        }
        if destinations.is_empty() {
            topics = topics_from_pages(pages);
        } else {
            if destinations
                .first_key_value()
                .is_some_and(|(page, _)| *page > 0)
            {
                for topic in &mut topics {
                    topic.parent_index = topic.parent_index.map(|parent| parent + 1);
                }
                for index in destinations.values_mut() {
                    *index += 1;
                }
                topics.insert(0, ParsedTopic::new("Front matter".into(), None));
                destinations.insert(0, 0);
            }
            let mut boundaries = destinations.into_iter().peekable();
            let mut owner = 0;
            for (page_index, page) in pages.into_iter().enumerate() {
                while boundaries
                    .peek()
                    .is_some_and(|(page, _)| *page <= page_index)
                {
                    if let Some((_, index)) = boundaries.next() {
                        owner = index;
                    }
                }
                if !page.text.trim().is_empty() {
                    topics[owner].sections.push(ParsedSection {
                        text: page.text,
                        page_ref: Some(format!("Page {}", page_index + 1)),
                    });
                }
            }
        }
        Ok((ParsedDocument { title, topics }, meta))
    }
}

fn topics_from_pages(pages: Vec<ExtractedPage>) -> Vec<ParsedTopic> {
    pages
        .into_iter()
        .enumerate()
        .filter(|(_, page)| !page.text.trim().is_empty())
        .map(|(index, page)| {
            let mut topic = ParsedTopic::new(format!("Page {}", index + 1), None);
            topic.sections.push(ParsedSection {
                text: page.text,
                page_ref: Some(format!("Page {}", index + 1)),
            });
            topic
        })
        .collect()
}

fn margin_key(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_repeated_margins(pages: &mut [ExtractedPage]) {
    let mut counts = HashMap::<(usize, String), usize>::new();
    let nonempty = pages
        .iter()
        .filter(|page| !page.text.trim().is_empty())
        .count();
    if nonempty < 5 {
        return;
    }
    for page in pages.iter() {
        for (side, candidates) in page.margins.iter().enumerate() {
            for key in candidates {
                *counts.entry((side, key.clone())).or_default() += 1;
            }
        }
    }
    let threshold = nonempty.div_ceil(5).max(5);
    for page in pages {
        let lines: Vec<_> = page.text.lines().collect();
        let visible: Vec<_> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty())
            .map(|(index, _)| index)
            .collect();
        if visible.len() < 6 {
            continue;
        }
        let mut remove = HashSet::new();
        for (side, candidates) in [(0, &visible[..2]), (1, &visible[visible.len() - 2..])] {
            for &index in candidates {
                let key = margin_key(lines[index]);
                let page_number = !key.is_empty() && key.chars().all(|ch| ch.is_ascii_digit());
                if page.margins[side].contains(&key)
                    && (page_number || counts.get(&(side, key)).copied().unwrap_or(0) >= threshold)
                {
                    remove.insert(index);
                }
            }
        }
        page.text = lines
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !remove.contains(index))
            .map(|(_, line)| line)
            .collect::<Vec<_>>()
            .join("\n");
    }
}

/// Render a single PDF page to PNG bytes. `page_number` is 1-based.
pub fn render_page_png(document_bytes: &[u8], page_number: u32) -> Result<Vec<u8>, IngestError> {
    if page_number == 0 {
        return Err(IngestError::Parse("page number must be at least 1".into()));
    }
    let pdfium = pdfium()?;
    let document = pdfium
        .load_pdf_from_byte_slice(document_bytes, None)
        .map_err(|e| IngestError::Parse(format!("could not open PDF: {e}")))?;
    let page_count = document.pages().len();
    let index = i32::try_from(page_number - 1)
        .map_err(|_| IngestError::Parse("page number is too large".into()))?;
    if index < 0 || index >= page_count {
        return Err(IngestError::Parse(format!(
            "page {} is out of range (document has {} pages)",
            page_number, page_count
        )));
    }
    let page = document.pages().get(index).map_err(|e| {
        IngestError::Parse(format!("could not load PDF page {}: {e}", page_number))
    })?;
    let width_pts = page.width().value as f32;
    let target_width = (width_pts * 1.5).round().max(1.0) as i32;
    let render_config = PdfRenderConfig::new()
        .set_target_width(target_width)
        .set_maximum_height(10_000)
        .render_form_data(true)
        .render_annotations(true);
    let bitmap = page
        .render_with_config(&render_config)
        .map_err(|e| IngestError::Parse(format!("could not render page {}: {e}", page_number)))?;
    let raster = bitmap
        .as_image()
        .map_err(|e| IngestError::Parse(format!("could not decode rendered page: {e}")))?;
    let mut png = Vec::new();
    raster
        .write_to(
            &mut std::io::Cursor::new(&mut png),
            image::ImageFormat::Png,
        )
        .map_err(|e| IngestError::Parse(format!("could not encode PNG: {e}")))?;
    Ok(png)
}
