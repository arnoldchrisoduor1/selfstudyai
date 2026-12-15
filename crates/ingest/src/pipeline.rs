use crate::chunk::chunk_document;
use crate::error::IngestError;
use crate::meta::{document_meta, DocumentMeta};
use crate::parser::{parser_for, PdfParser};
use crate::types::ChunkDraft;

#[derive(Debug)]
pub struct PipelineResult {
    pub title: String,
    pub topics: Vec<(String, Option<usize>, bool)>,
    pub chunks: Vec<ChunkDraft>,
    pub metadata: DocumentMeta,
}

pub fn run_pipeline(bytes: &[u8], file_name: &str) -> Result<PipelineResult, IngestError> {
    run_pipeline_inner(bytes, file_name, false)
}

pub fn run_pipeline_stages(bytes: &[u8], file_name: &str) -> Result<PipelineResult, IngestError> {
    run_pipeline_inner(bytes, file_name, true)
}

fn run_pipeline_inner(
    bytes: &[u8],
    file_name: &str,
    stages: bool,
) -> Result<PipelineResult, IngestError> {
    let parser = if stages {
        crate::parser::parser_for_stages(file_name)
    } else {
        parser_for(file_name)
    }
    .ok_or_else(|| IngestError::UnsupportedFormat(file_name.to_string()))?;
    let (doc, metadata) = if file_name.to_ascii_lowercase().ends_with(".pdf") {
        PdfParser.parse_with_metadata(bytes, file_name)?
    } else {
        (
            parser.parse(bytes, file_name)?,
            document_meta(bytes, file_name),
        )
    };
    let chunks = chunk_document(&doc, 500, 50);
    let topics = doc
        .topics
        .iter()
        .map(|t| (t.title.clone(), t.parent_index, false))
        .collect();
    Ok(PipelineResult {
        title: doc.title,
        topics,
        chunks,
        metadata,
    })
}
