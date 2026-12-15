//! Source ingestion: parse study files into topics and chunks.
//!
//! PDF support depends on an embedded text layer; scanned image-only PDFs
//! return [`IngestError::NoText`].

mod chunk;
mod error;
mod hash;
mod meta;
mod ocr;
mod parser;
mod section_classify;
mod text_normalize;
mod pipeline;
mod types;

pub use chunk::{chunk_document, estimate_tokens};
pub use error::IngestError;
pub use hash::content_hash;
pub use meta::{document_meta, DocumentMeta};
pub use parser::{
    parser_for, parser_for_stages, render_page_png, EpubParser, MarkdownParser, Parser, PdfParser,
    TxtParser,
};
pub use pipeline::{run_pipeline, run_pipeline_stages, PipelineResult, TopicDraft};
pub use text_normalize::repair_hyphenation_linebreaks;
pub use ocr::run_ocr;
pub use types::{ChunkDraft, ParsedDocument, ParsedSection, ParsedTopic};

/// Lightweight status hook for the API health banner.
pub struct IngestPipeline;

impl IngestPipeline {
    pub fn status() -> &'static str {
        "ready"
    }
}