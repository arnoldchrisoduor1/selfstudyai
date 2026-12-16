use std::sync::Arc;

use ai::{ChatMessage, Provider};
use study_core::{
    Citation, CognitiveLevel, GoldStatus, GroundingMode, NewQuestion, QuestionKind, PROMPT_VERSION,
};

use crate::dedupe::filter_near_duplicates;
use crate::error::QuestionsError;
use crate::mix::allocate_levels;
use crate::prompt::{generation_system_prompt, generation_user_prompt, wrap_untrusted};
use crate::schema::{
    parse_generated_questions, validate_generated, GeneratedCitation, GeneratedQuestionJson,
};
use crate::web_search::WebSearchProvider;
use study_core::CognitiveMix;

#[derive(Debug, Clone)]
pub struct ChunkContext {
    pub id: String,
    pub text: String,
    pub topic_id: String,
    pub source_id: String,
    pub is_core_topic: bool,
}

#[derive(Debug, Clone)]
pub struct GenerateRequest {
    pub subject_id: String,
    pub grounding: GroundingMode,
    pub burst_size: usize,
    pub mix: CognitiveMix,
    pub chunks: Vec<ChunkContext>,
    pub topic_query: Option<String>,
    pub existing_stems: Vec<(String, String)>,
    pub dedupe_threshold: f32,
    pub provider_label: String,
    pub propose_gold_for_core: bool,
    /// When false, that kind is dropped from the generation cycle. Both true by default.
    pub include_mcq: bool,
    pub include_written: bool,
    /// Hashes of questions the learner has already seen (see `question_hashes`).
    pub seen_hashes: Vec<String>,
    /// Concepts the learner is shaky on; ask about them from a different angle.
    pub focus_concepts: Vec<String>,
    /// Extra steer used on retries so a regenerated burst differs from the last.
    pub variation_hint: Option<String>,
}

/// Marker the API puts at the start of chunk text that came from a book's exercise section.
pub const EXERCISE_MARKER: &str = "[BOOK EXERCISE] ";

fn fnv64(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn normalize_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Stable hashes for a question: one for the stem and one for the stem with its sorted options.
pub fn question_hashes(stem: &str, options: Option<&[String]>) -> (String, String) {
    let stem_norm = normalize_text(stem);
    let mut opts: Vec<String> = options
        .unwrap_or(&[])
        .iter()
        .map(|o| normalize_text(o))
        .collect();
    opts.sort();
    let stem_hash = format!("s{:016x}", fnv64(&stem_norm));
    let full_hash = format!("f{:016x}", fnv64(&format!("{stem_norm}|{}", opts.join("|"))));
    (stem_hash, full_hash)
}

fn extra_prompt(request: &GenerateRequest) -> String {
    let mut out = String::new();
    if !request.focus_concepts.is_empty() {
        out.push_str(
            "\nThe learner is shaky on these concepts. Include at least one question on them, \
             approached from a different angle than a plain definition:\n",
        );
        for concept in request.focus_concepts.iter().take(5) {
            out.push_str(&format!("- {concept}\n"));
        }
    }
    if request.chunks.iter().any(|c| c.text.starts_with(EXERCISE_MARKER)) {
        out.push_str(
            "\nPassages marked [BOOK EXERCISE] are exercises from the book. Turn them into \
             self-contained questions with a correct answer key; do not copy them verbatim.\n",
        );
    }
    if let Some(hint) = request.variation_hint.as_deref().filter(|h| !h.trim().is_empty()) {
        out.push_str(&format!("\nVariation: {hint}\n"));
    }
    out
}

#[derive(Debug, Clone)]
pub struct GenerateResult {
    pub questions: Vec<NewQuestion>,
    pub partial_error: Option<String>,
}

pub async fn generate_burst(
    provider: Arc<dyn Provider>,
    web: Option<Arc<dyn WebSearchProvider>>,
    request: GenerateRequest,
) -> Result<GenerateResult, QuestionsError> {
    let levels = allocate_levels(request.burst_size, &request.mix);
    let kinds = cycle_kinds(request.burst_size, request.include_mcq, request.include_written);
    let (source_blocks, allowed_chunk_ids, online_hit) =
        build_source_blocks(&request, web).await?;

    let system = generation_system_prompt(request.grounding);
    let mut user = generation_user_prompt(
        request.grounding,
        &levels,
        &kinds,
        &source_blocks,
        request.topic_query.as_deref(),
        &request.existing_stems,
    );
    user.push_str(&extra_prompt(&request));
    let messages = [
        ChatMessage {
            role: "system".into(),
            content: system,
        },
        ChatMessage {
            role: "user".into(),
            content: user,
        },
    ];

    let mut raw = provider
        .chat(&messages)
        .await
        .map_err(|e| QuestionsError::Provider(e.to_string()))?;
    let mut parsed = match parse_and_validate(&raw, request.grounding, allowed_chunk_ids.as_deref())
    {
        Ok(items) => items,
        Err(first_err) => {
            let retry_messages = [
                messages[0].clone(),
                messages[1].clone(),
                ChatMessage {
                    role: "assistant".into(),
                    content: raw.clone(),
                },
                ChatMessage {
                    role: "user".into(),
                    content: format!(
                        "Your previous output failed validation: {first_err}. \
                         Return corrected JSON only."
                    ),
                },
            ];
            raw = provider
                .chat(&retry_messages)
                .await
                .map_err(|e| QuestionsError::Provider(e.to_string()))?;
            parse_and_validate(&raw, request.grounding, allowed_chunk_ids.as_deref()).map_err(
                |e| QuestionsError::Generation(format!("invalid after retry: {e}")),
            )?
        }
    };

    parsed.retain(|item| !is_meta_book_stem(&item.stem));

    if !request.seen_hashes.is_empty() {
        let seen: std::collections::HashSet<&str> =
            request.seen_hashes.iter().map(String::as_str).collect();
        parsed.retain(|item| {
            let (stem_hash, full_hash) = question_hashes(&item.stem, item.options.as_deref());
            !seen.contains(stem_hash.as_str()) && !seen.contains(full_hash.as_str())
        });
        if parsed.is_empty() {
            return Err(QuestionsError::Generation(
                "all generated questions were already seen".into(),
            ));
        }
    }

    // Align to requested burst size if model returned extras/short.
    parsed.truncate(request.burst_size);

    let stems: Vec<String> = parsed.iter().map(|q| q.stem.clone()).collect();
    let embeds = provider
        .embed(&stems)
        .await
        .map_err(|e| QuestionsError::Provider(e.to_string()))?;
    let existing_texts: Vec<String> = request.existing_stems.iter().map(|(_, s)| s.clone()).collect();
    let existing_embeds = if existing_texts.is_empty() {
        Vec::new()
    } else {
        provider
            .embed(&existing_texts)
            .await
            .map_err(|e| QuestionsError::Provider(e.to_string()))?
    };
    let candidates: Vec<(String, Vec<f32>)> = stems
        .into_iter()
        .zip(embeds.into_iter())
        .collect();
    let existing_pairs: Vec<(String, Vec<f32>)> = existing_texts
        .into_iter()
        .zip(existing_embeds.into_iter())
        .collect();
    let kept = filter_near_duplicates(&candidates, &existing_pairs, request.dedupe_threshold)?;

    let mut questions = Vec::new();
    let mut partial_error = None;
    for (pos, idx) in kept.into_iter().enumerate() {
        let item = &parsed[idx];
        let level = levels
            .get(pos)
            .copied()
            .unwrap_or(CognitiveLevel::Recall);
        match to_new_question(item, &request, level, online_hit.as_ref()) {
            Ok(q) => questions.push(q),
            Err(err) => {
                partial_error = Some(err.to_string());
            }
        }
    }

    if questions.is_empty() {
        return Err(QuestionsError::Generation(
            partial_error.unwrap_or_else(|| "no questions generated".into()),
        ));
    }

    Ok(GenerateResult {
        questions,
        partial_error,
    })
}

pub fn is_meta_book_stem(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    lower.contains("isbn")
        || lower.contains("author of")
        || lower.contains("according to the preface")
        || lower.contains("according to the notes")
        || lower.contains("according to the passage")
        || lower.contains("second edition of hands-on")
        || lower.contains("who is the author")
        || lower.contains("publisher")
        || lower.contains("o'reilly")
}

fn cycle_kinds(n: usize, include_mcq: bool, include_written: bool) -> Vec<QuestionKind> {
    let allowed: Vec<QuestionKind> = match (include_mcq, include_written) {
        (true, true) => vec![QuestionKind::Mcq, QuestionKind::Written],
        (true, false) => vec![QuestionKind::Mcq],
        (false, true) => vec![QuestionKind::Written],
        (false, false) => vec![QuestionKind::Mcq, QuestionKind::Written],
    };
    (0..n)
        .map(|i| allowed[i % allowed.len()])
        .collect()
}

async fn build_source_blocks(
    request: &GenerateRequest,
    web: Option<Arc<dyn WebSearchProvider>>,
) -> Result<(Vec<String>, Option<Vec<String>>, Option<(String, String)>), QuestionsError> {
    match request.grounding {
        GroundingMode::Notes => {
            if request.chunks.is_empty() {
                return Err(QuestionsError::Invalid("notes mode requires chunks"));
            }
            let allowed: Vec<String> = request.chunks.iter().map(|c| c.id.clone()).collect();
            let blocks = request
                .chunks
                .iter()
                .map(|c| wrap_untrusted(&format!("chunk_id={}", c.id), &c.text))
                .collect();
            Ok((blocks, Some(allowed), None))
        }
        GroundingMode::Online => {
            // Expert / open-knowledge mode. Model uses subject expertise; web is optional.
            let subject = request
                .topic_query
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("the learner's current subject")
                .to_owned();
            let mut blocks = vec![wrap_untrusted("subject_focus", &subject)];
            if !request.existing_stems.is_empty() {
                let prior = request
                    .existing_stems
                    .iter()
                    .take(12)
                    .enumerate()
                    .map(|(i, (_, stem))| format!("{}. {stem}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n");
                blocks.push(wrap_untrusted("prior_questions", &prior));
            }
            for chunk in request.chunks.iter().take(3) {
                let snippet: String = chunk.text.chars().take(500).collect();
                if !snippet.trim().is_empty() {
                    blocks.push(wrap_untrusted(
                        "field_orientation_notes",
                        &snippet,
                    ));
                }
            }
            // Optional real web orientation only — skip canned mock osmosis hits.
            if let Some(searcher) = web {
                let query = subject.clone();
                if let Ok(hits) = searcher.search(&query, 2).await {
                    for hit in hits {
                        let looks_mock_osmosis = hit.url.contains("example.com/osmosis")
                            || hit.excerpt.to_lowercase().contains("osmosis");
                        if looks_mock_osmosis && !query.to_lowercase().contains("osmosis") {
                            continue;
                        }
                        let excerpt = if hit.excerpt.chars().count() > 400 {
                            hit.excerpt.chars().take(400).collect::<String>()
                        } else {
                            hit.excerpt.clone()
                        };
                        blocks.push(wrap_untrusted(
                            &format!("url={}", hit.url),
                            &format!("{}\n{}", hit.title, excerpt),
                        ));
                    }
                }
            }
            let mut excerpt = format!("Expert field knowledge for: {subject}");
            if excerpt.chars().count() > 400 {
                excerpt = excerpt.chars().take(400).collect();
            }
            Ok((
                blocks,
                None,
                Some(("knowledge://field-expertise".into(), excerpt)),
            ))
        }
    }
}

fn parse_and_validate(
    raw: &str,
    grounding: GroundingMode,
    allowed: Option<&[String]>,
) -> Result<Vec<GeneratedQuestionJson>, QuestionsError> {
    let items = parse_generated_questions(raw)?;
    if items.is_empty() {
        return Err(QuestionsError::validation("empty questions"));
    }
    for item in &items {
        validate_generated(item, grounding, allowed)?;
    }
    Ok(items)
}

fn to_new_question(
    item: &GeneratedQuestionJson,
    request: &GenerateRequest,
    level: CognitiveLevel,
    online_hit: Option<&(String, String)>,
) -> Result<NewQuestion, QuestionsError> {
    let kind = QuestionKind::parse(item.kind.trim()).map_err(QuestionsError::Invalid)?;
    let citation_value = match (&item.citations, request.grounding) {
        (GeneratedCitation::Notes { chunk_ids }, GroundingMode::Notes) => {
            serde_json::to_value(Citation::Notes {
                chunk_ids: chunk_ids.clone(),
            })
            .map_err(|e| QuestionsError::validation(e.to_string()))?
        }
        (GeneratedCitation::Online { url, excerpt }, GroundingMode::Online) => {
            serde_json::to_value(Citation::Online {
                url: url.clone(),
                excerpt: excerpt.clone(),
            })
            .map_err(|e| QuestionsError::validation(e.to_string()))?
        }
        (_, GroundingMode::Online) => {
            let (url, excerpt) = online_hit
                .cloned()
                .ok_or(QuestionsError::Invalid("online citation missing"))?;
            serde_json::to_value(Citation::Online { url, excerpt })
                .map_err(|e| QuestionsError::validation(e.to_string()))?
        }
        _ => return Err(QuestionsError::Invalid("citation grounding mismatch")),
    };

    let (source_id, topic_id, propose_gold) = match request.grounding {
        GroundingMode::Notes => {
            let chunk_ids = match &item.citations {
                GeneratedCitation::Notes { chunk_ids } => chunk_ids.clone(),
                _ => Vec::new(),
            };
            let ctx = request
                .chunks
                .iter()
                .find(|c| chunk_ids.iter().any(|id| id == &c.id));
            (
                ctx.map(|c| c.source_id.clone()),
                ctx.map(|c| c.topic_id.clone()),
                ctx.map(|c| c.is_core_topic).unwrap_or(false) && request.propose_gold_for_core,
            )
        }
        GroundingMode::Online => (None, None, false),
    };

    let gold_status = if propose_gold {
        GoldStatus::Proposed
    } else {
        GoldStatus::None
    };

    // Models tend to put the right answer first; order by a stem-keyed hash so position varies.
    let options = item.options.as_ref().map(|opts| {
        let mut shuffled = opts.clone();
        shuffled.sort_by_key(|o| fnv64(&format!("{}|{o}", item.stem)));
        serde_json::to_value(shuffled).unwrap_or(serde_json::Value::Null)
    });

    let from_exercise = request
        .chunks
        .iter()
        .any(|c| c.text.starts_with(EXERCISE_MARKER) && citation_cites(&citation_value, &c.id));
    let generated_by = if from_exercise {
        format!("{}+book_exercise", request.provider_label)
    } else {
        request.provider_label.clone()
    };

    NewQuestion {
        subject_id: request.subject_id.clone(),
        source_id,
        topic_id,
        kind: kind.as_str().to_owned(),
        cognitive_level: level.as_str().to_owned(),
        stem: item.stem.clone(),
        options,
        correct_option: item.correct_option.clone(),
        model_answer: item.model_answer.clone(),
        explanation: item.explanation.clone(),
        grounding: request.grounding.as_str().to_owned(),
        citations: citation_value,
        is_gold: false,
        gold_status: gold_status.as_str().to_owned(),
        status: "active".into(),
        generated_by: Some(generated_by),
        prompt_version: Some(PROMPT_VERSION.into()),
    }
    .normalized()
    .map_err(QuestionsError::Invalid)
}

fn citation_cites(citation: &serde_json::Value, chunk_id: &str) -> bool {
    citation
        .get("chunk_ids")
        .and_then(|v| v.as_array())
        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(chunk_id)))
}
