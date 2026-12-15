use crate::chunk::chunk_document;
use crate::error::IngestError;
use crate::meta::{document_meta, DocumentMeta};
use crate::parser::{parser_for, PdfParser};
use crate::section_classify::classify_document_topics;
use crate::types::ChunkDraft;
use study_core::TopicRole;

#[derive(Debug, Clone)]
pub struct TopicDraft {
    pub title: String,
    pub parent_index: Option<usize>,
    pub is_core: bool,
    pub role: TopicRole,
    pub include_in_study: bool,
}

#[derive(Debug)]
pub struct PipelineResult {
    pub title: String,
    pub topics: Vec<TopicDraft>,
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
    let (mut doc, metadata) = if file_name.to_ascii_lowercase().ends_with(".pdf") {
        PdfParser.parse_with_metadata(bytes, file_name)?
    } else {
        (
            parser.parse(bytes, file_name)?,
            document_meta(bytes, file_name),
        )
    };
    classify_document_topics(&mut doc.topics);
    let chunks = chunk_document(&doc, 500, 50);
    let topics = doc
        .topics
        .iter()
        .map(|t| TopicDraft {
            title: t.title.clone(),
            parent_index: t.parent_index,
            is_core: t.is_core,
            role: t.role,
            include_in_study: t.include_in_study,
        })
        .collect();
    Ok(PipelineResult {
        title: doc.title,
        topics,
        chunks,
        metadata,
    })
}
