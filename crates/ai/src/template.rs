//! Deterministic template provider used as fallback and as the template mode.

use async_trait::async_trait;
use sha2::{Digest, Sha256};

use crate::error::AiError;
use crate::provider::Provider;
use crate::types::ChatMessage;

pub struct TemplateProvider {
    embedding_dimensions: usize,
}

impl TemplateProvider {
    pub fn new(embedding_dimensions: usize) -> Result<Self, AiError> {
        if embedding_dimensions == 0 {
            return Err(AiError::config("embedding_dimensions must be greater than zero"));
        }
        Ok(Self {
            embedding_dimensions,
        })
    }

    fn embed_one(text: &str, dimensions: usize) -> Vec<f32> {
        let hash = Sha256::digest(text.as_bytes());
        let mut out = Vec::with_capacity(dimensions);
        for i in 0..dimensions {
            let byte = hash[i % hash.len()];
            out.push((byte as f32 / 127.5) - 1.0);
        }
        out
    }

    fn extract_chunk_ids(content: &str) -> Vec<String> {
        let mut ids = Vec::new();
        let mut rest = content;
        while let Some(idx) = rest.find("chunk_id=") {
            let after = &rest[idx + "chunk_id=".len()..];
            let end = after
                .find(|c: char| c.is_whitespace() || c == '\n')
                .unwrap_or(after.len());
            let id = after[..end].trim().to_owned();
            if !id.is_empty() {
                ids.push(id);
            }
            rest = &after[end..];
        }
        if ids.is_empty() {
            ids.push("template-chunk".into());
        }
        ids
    }

    fn count_requested(content: &str) -> usize {
        content
            .lines()
            .find_map(|line| {
                let trimmed = line.trim();
                trimmed
                    .strip_prefix("count=")
                    .or_else(|| trimmed.strip_prefix("Generate "))
                    .and_then(|raw| {
                        raw.split_whitespace()
                            .next()
                            .and_then(|token| token.parse().ok())
                    })
            })
            .unwrap_or(1)
            .clamp(1, 20)
    }
}

#[async_trait]
impl Provider for TemplateProvider {
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, AiError> {
        Ok(texts
            .iter()
            .map(|text| Self::embed_one(text, self.embedding_dimensions))
            .collect())
    }

    async fn chat(&self, messages: &[ChatMessage]) -> Result<String, AiError> {
        let content = messages
            .iter()
            .rev()
            .find(|message| message.role == "user")
            .map(|message| message.content.as_str())
            .unwrap_or("");
        if content.contains("\"answer\"") || content.contains("citation_ids") {
            let ids = Self::extract_chunk_ids(content);
            let quote = content
                .lines()
                .find(|line| line.contains("chunk_id="))
                .unwrap_or("Template answer from notes.")
                .chars()
                .take(500)
                .collect::<String>();
            return Ok(serde_json::json!({
                "answer": quote,
                "citation_ids": ids.into_iter().take(3).collect::<Vec<_>>(),
            })
            .to_string());
        }
        let count = Self::count_requested(content);
        let chunk_ids = Self::extract_chunk_ids(content);
        let mut questions = Vec::new();
        for index in 0..count {
            let chunk = chunk_ids
                .get(index % chunk_ids.len())
                .cloned()
                .unwrap_or_else(|| "template-chunk".into());
            questions.push(serde_json::json!({
                "kind": if index % 2 == 0 { "mcq" } else { "written" },
                "cognitive_level": "recall",
                "stem": format!("Template question {} about the notes.", index + 1),
                "options": ["Option A", "Option B", "Option C", "Option D"],
                "correct_option": "Option A",
                "model_answer": null,
                "explanation": "Template explanation",
                "citations": {"type":"notes","chunk_ids":[chunk]},
            }));
        }
        Ok(serde_json::json!({ "questions": questions }).to_string())
    }
}
