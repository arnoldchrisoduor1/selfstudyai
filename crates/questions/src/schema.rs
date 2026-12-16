use serde::{Deserialize, Serialize};
use study_core::{Citation, CognitiveLevel, GroundingMode, QuestionKind};

use crate::error::QuestionsError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedQuestionJson {
    pub kind: String,
    pub cognitive_level: String,
    pub stem: String,
    #[serde(default)]
    pub options: Option<Vec<String>>,
    #[serde(default)]
    pub correct_option: Option<String>,
    #[serde(default)]
    pub model_answer: Option<String>,
    #[serde(default)]
    pub explanation: Option<String>,
    pub citations: GeneratedCitation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GeneratedCitation {
    Notes { chunk_ids: Vec<String> },
    Online { url: String, excerpt: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeJson {
    pub score: f32,
    pub verdict: String,
    #[serde(default)]
    pub corrections: Vec<String>,
    #[serde(default)]
    pub additions: Vec<String>,
    #[serde(default)]
    pub missing_points: Vec<String>,
    #[serde(default)]
    pub confidence: f32,
}

pub fn extract_json_value(raw: &str) -> Result<serde_json::Value, QuestionsError> {
    let trimmed = raw.trim();
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        return Ok(value);
    }
    if let Some(start) = trimmed.find("```") {
        let after = &trimmed[start + 3..];
        let after = after.strip_prefix("json").unwrap_or(after).trim_start();
        if let Some(end) = after.find("```") {
            let block = after[..end].trim();
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(block) {
                return Ok(value);
            }
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&trimmed[start..=end]) {
                return Ok(value);
            }
        }
    }
    if let (Some(start), Some(end)) = (trimmed.find('['), trimmed.rfind(']')) {
        if end > start {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&trimmed[start..=end]) {
                return Ok(value);
            }
        }
    }
    Err(QuestionsError::validation("response is not valid JSON"))
}

pub fn parse_generated_questions(raw: &str) -> Result<Vec<GeneratedQuestionJson>, QuestionsError> {
    let mut value = extract_json_value(raw)?;
    if let Some(arr) = value.as_array_mut() {
        return arr
            .iter_mut()
            .map(|item| {
                normalize_question_value(item);
                serde_json::from_value::<GeneratedQuestionJson>(item.clone())
                    .map_err(|e| QuestionsError::validation(format!("question schema: {e}")))
            })
            .collect();
    }
    if value.get("questions").and_then(|v| v.as_array()).is_some() {
        if let Some(questions) = value.get_mut("questions").and_then(|v| v.as_array_mut()) {
            for item in questions.iter_mut() {
                normalize_question_value(item);
            }
        }
        let questions = value.get("questions").cloned().unwrap();
        return serde_json::from_value::<Vec<GeneratedQuestionJson>>(questions)
            .map_err(|e| QuestionsError::validation(format!("questions array: {e}")));
    }
    normalize_question_value(&mut value);
    serde_json::from_value::<GeneratedQuestionJson>(value)
        .map(|q| vec![q])
        .map_err(|e| QuestionsError::validation(format!("question schema: {e}")))
}

/// Models often emit looser shapes than the schema. Coerce common variants in place.
fn normalize_question_value(value: &mut serde_json::Value) {
    let Some(obj) = value.as_object_mut() else {
        return;
    };

    if let Some(citations) = obj.get_mut("citations") {
        normalize_citations(citations);
    }

    let mut derived_correct: Option<String> = None;
    if let Some(options) = obj.get_mut("options") {
        derived_correct = normalize_options(options);
    }
    if obj
        .get("correct_option")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none()
    {
        if let Some(correct) = derived_correct {
            obj.insert("correct_option".into(), serde_json::Value::String(correct));
        }
    }
}

fn normalize_citations(citations: &mut serde_json::Value) {
    match citations {
        serde_json::Value::String(id) => {
            let id = id.trim().to_owned();
            if !id.is_empty() {
                *citations = serde_json::json!({ "chunk_ids": [id] });
            }
        }
        serde_json::Value::Array(items) => {
            let mut chunk_ids = Vec::new();
            for item in items.iter() {
                if let Some(id) = item.as_str() {
                    let id = id.trim();
                    if !id.is_empty() {
                        chunk_ids.push(id.to_owned());
                    }
                    continue;
                }
                if let Some(obj) = item.as_object() {
                    for key in ["chunk_id", "chunk_ids", "id"] {
                        if let Some(id) = obj.get(key).and_then(|v| v.as_str()) {
                            let id = id.trim();
                            if !id.is_empty() {
                                chunk_ids.push(id.to_owned());
                            }
                            break;
                        }
                        if let Some(arr) = obj.get(key).and_then(|v| v.as_array()) {
                            for v in arr {
                                if let Some(id) = v.as_str() {
                                    let id = id.trim();
                                    if !id.is_empty() {
                                        chunk_ids.push(id.to_owned());
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
            if !chunk_ids.is_empty() {
                *citations = serde_json::json!({ "chunk_ids": chunk_ids });
            }
        }
        serde_json::Value::Object(map) => {
            if map.contains_key("chunk_ids") || (map.contains_key("url") && map.contains_key("excerpt"))
            {
                return;
            }
            for key in ["chunk_id", "id"] {
                if let Some(id) = map.get(key).and_then(|v| v.as_str()) {
                    let id = id.trim();
                    if !id.is_empty() {
                        *citations = serde_json::json!({ "chunk_ids": [id] });
                        return;
                    }
                }
            }
        }
        _ => {}
    }
}

fn normalize_options(options: &mut serde_json::Value) -> Option<String> {
    let items = options.as_array()?;
    if items.iter().all(|item| item.is_string()) {
        return None;
    }

    let mut texts = Vec::new();
    let mut correct: Option<String> = None;
    for item in items {
        if let Some(text) = item.as_str() {
            let text = text.trim();
            if !text.is_empty() {
                texts.push(text.to_owned());
            }
            continue;
        }
        let Some(obj) = item.as_object() else {
            continue;
        };
        let text = ["option", "text", "label", "value", "answer"]
            .iter()
            .find_map(|key| obj.get(*key).and_then(|v| v.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let Some(text) = text else {
            continue;
        };
        if obj.get("correct").and_then(|v| v.as_bool()) == Some(true) {
            correct = Some(text.clone());
        }
        texts.push(text);
    }
    if texts.len() >= 2 {
        *options = serde_json::Value::Array(
            texts
                .into_iter()
                .map(serde_json::Value::String)
                .collect(),
        );
    }
    correct
}

pub fn validate_generated(
    item: &GeneratedQuestionJson,
    grounding: GroundingMode,
    allowed_chunk_ids: Option<&[String]>,
) -> Result<(), QuestionsError> {
    let kind = QuestionKind::parse(item.kind.trim())
        .map_err(QuestionsError::Invalid)?;
    let _level = CognitiveLevel::parse(item.cognitive_level.trim())
        .map_err(QuestionsError::Invalid)?;
    if item.stem.trim().is_empty() {
        return Err(QuestionsError::Invalid("stem required"));
    }
    match kind {
        QuestionKind::Mcq => {
            let options = item
                .options
                .as_ref()
                .ok_or(QuestionsError::Invalid("mcq requires options"))?;
            if options.len() < 2 {
                return Err(QuestionsError::Invalid("mcq requires at least 2 options"));
            }
            let correct = item
                .correct_option
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or(QuestionsError::Invalid("mcq requires correct_option"))?;
            if !options.iter().any(|o| o == correct) {
                return Err(QuestionsError::Invalid("correct_option must match an option"));
            }
        }
        QuestionKind::Written => {
            if item
                .model_answer
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .is_none()
            {
                return Err(QuestionsError::Invalid("written requires model_answer"));
            }
        }
    }

    let citation = match &item.citations {
        GeneratedCitation::Notes { chunk_ids } => Citation::Notes {
            chunk_ids: chunk_ids.clone(),
        },
        GeneratedCitation::Online { url, excerpt } => Citation::Online {
            url: url.clone(),
            excerpt: excerpt.clone(),
        },
    };
    citation
        .validate()
        .map_err(QuestionsError::Invalid)?;
    match (grounding, &citation) {
        (GroundingMode::Notes, Citation::Notes { chunk_ids }) => {
            let allowed = allowed_chunk_ids.ok_or(QuestionsError::Invalid("chunk allow-list required"))?;
            if chunk_ids.iter().any(|id| !allowed.iter().any(|a| a == id)) {
                return Err(QuestionsError::Invalid("citation chunk_id not in retrieved chunks"));
            }
        }
        (GroundingMode::Online, Citation::Online { .. }) => {}
        _ => return Err(QuestionsError::Invalid("citations type must match grounding")),
    }
    Ok(())
}

pub fn parse_grade(raw: &str) -> Result<GradeJson, QuestionsError> {
    let mut value = extract_json_value(raw)?;
    if let Some(obj) = value.as_object() {
        if let Some(inner) = obj
            .get("grade")
            .cloned()
            .filter(|inner| inner.is_object())
            .or_else(|| obj.get("result").cloned().filter(|inner| inner.is_object()))
        {
            value = inner;
        }
    }
    let Some(obj) = value.as_object_mut() else {
        return Err(QuestionsError::validation("grade schema: expected an object"));
    };
    coerce_score(obj);
    coerce_verdict(obj);
    for key in ["corrections", "additions", "missing_points"] {
        if let Some(field) = obj.get(key).cloned() {
            obj.insert(key.to_owned(), string_list(&field));
        }
    }
    coerce_confidence(obj);
    let grade: GradeJson = serde_json::from_value(value)
        .map_err(|e| QuestionsError::validation(format!("grade schema: {e}")))?;
    if !(0.0..=1.0).contains(&grade.score) {
        return Err(QuestionsError::Invalid("score must be 0..=1"));
    }
    study_core::AttemptVerdict::parse(grade.verdict.trim()).map_err(QuestionsError::Invalid)?;
    if !(0.0..=1.0).contains(&grade.confidence) {
        return Err(QuestionsError::Invalid("confidence must be 0..=1"));
    }
    Ok(grade)
}

fn coerce_score(obj: &mut serde_json::Map<String, serde_json::Value>) {
    let Some(raw) = obj.get("score").cloned() else {
        return;
    };
    let number = match raw {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(text) => text.trim().trim_end_matches('%').parse::<f64>().ok(),
        _ => None,
    };
    let Some(mut number) = number else {
        return;
    };
    if number > 1.0 && number <= 100.0 {
        number /= 100.0;
    }
    number = number.clamp(0.0, 1.0);
    obj.insert("score".into(), serde_json::json!(number));
}

fn coerce_verdict(obj: &mut serde_json::Map<String, serde_json::Value>) {
    let raw = obj
        .get("verdict")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '-'], "_");
    let verdict = match raw.as_str() {
        "correct" | "right" | "yes" | "true" | "pass" => "correct",
        "incorrect" | "wrong" | "no" | "false" | "fail" => "incorrect",
        "partial" | "partially_correct" | "partial_credit" | "partially" => "partial",
        _ => {
            let score = obj.get("score").and_then(|value| value.as_f64()).unwrap_or(0.0);
            if score >= 0.85 {
                "correct"
            } else if score >= 0.2 {
                "partial"
            } else {
                "incorrect"
            }
        }
    };
    obj.insert("verdict".into(), serde_json::json!(verdict));
}

fn coerce_confidence(obj: &mut serde_json::Map<String, serde_json::Value>) {
    let number = match obj.get("confidence") {
        Some(serde_json::Value::Number(n)) => n.as_f64(),
        Some(serde_json::Value::String(text)) => text.trim().parse::<f64>().ok(),
        _ => None,
    };
    let mut number = number.unwrap_or(0.7);
    if number > 1.0 && number <= 100.0 {
        number /= 100.0;
    }
    obj.insert("confidence".into(), serde_json::json!(number.clamp(0.0, 1.0)));
}

fn string_list(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                serde_json::json!([])
            } else {
                serde_json::json!([trimmed])
            }
        }
        serde_json::Value::Array(items) => {
            let texts: Vec<String> = items
                .iter()
                .filter_map(|item| match item {
                    serde_json::Value::String(text) => {
                        let trimmed = text.trim();
                        if trimmed.is_empty() {
                            None
                        } else {
                            Some(trimmed.to_owned())
                        }
                    }
                    serde_json::Value::Object(obj) => ["text", "point", "item", "content"]
                        .iter()
                        .find_map(|key| obj.get(*key).and_then(|v| v.as_str()))
                        .map(str::trim)
                        .filter(|text| !text.is_empty())
                        .map(str::to_owned),
                    _ => None,
                })
                .collect();
            serde_json::json!(texts)
        }
        _ => serde_json::json!([]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_mcq_with_chunk_citations() {
        let q = GeneratedQuestionJson {
            kind: "mcq".into(),
            cognitive_level: "recall".into(),
            stem: "What is X?".into(),
            options: Some(vec!["A".into(), "B".into()]),
            correct_option: Some("A".into()),
            model_answer: None,
            explanation: Some("because".into()),
            citations: GeneratedCitation::Notes {
                chunk_ids: vec!["c1".into()],
            },
        };
        validate_generated(&q, GroundingMode::Notes, Some(&["c1".into()])).unwrap();
    }

    #[test]
    fn rejects_notes_question_without_valid_citation() {
        let q = GeneratedQuestionJson {
            kind: "written".into(),
            cognitive_level: "apply".into(),
            stem: "Explain X".into(),
            options: None,
            correct_option: None,
            model_answer: Some("Y".into()),
            explanation: None,
            citations: GeneratedCitation::Notes {
                chunk_ids: vec!["missing".into()],
            },
        };
        assert!(validate_generated(&q, GroundingMode::Notes, Some(&["c1".into()])).is_err());
    }

    #[test]
    fn parse_questions_retries_friendly_wrapper() {
        let raw = r#"{"questions":[{"kind":"written","cognitive_level":"recall","stem":"S","model_answer":"A","citations":{"chunk_ids":["c1"]}}]}"#;
        let parsed = parse_generated_questions(raw).unwrap();
        assert_eq!(parsed.len(), 1);
    }

    #[test]
    fn parse_normalizes_bare_citation_ids_and_option_objects() {
        let raw = r#"{
          "questions":[{
            "kind":"mcq",
            "cognitive_level":"recall",
            "stem":"What is X?",
            "options":[
              {"option":"A tree","correct":false},
              {"option":"A graph","correct":true}
            ],
            "explanation":"because",
            "citations":["c1"]
          }]
        }"#;
        let parsed = parse_generated_questions(raw).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(
            parsed[0].options.as_ref().unwrap(),
            &vec!["A tree".to_string(), "A graph".to_string()]
        );
        assert_eq!(parsed[0].correct_option.as_deref(), Some("A graph"));
        match &parsed[0].citations {
            GeneratedCitation::Notes { chunk_ids } => assert_eq!(chunk_ids, &vec!["c1".to_string()]),
            GeneratedCitation::Online { .. } => panic!("expected notes citations"),
        }
        validate_generated(&parsed[0], GroundingMode::Notes, Some(&["c1".into()])).unwrap();
    }

    #[test]
    fn parse_grade_accepts_model_shaped_json() {
        let raw = r#"```json
        {"score":"80%","verdict":"partially_correct","additions":"covers the main idea","corrections":[{"text":"missed the second point"}],"confidence":80}
        ```"#;
        let grade = parse_grade(raw).unwrap();
        assert!((grade.score - 0.8).abs() < 0.001);
        assert_eq!(grade.verdict, "partial");
        assert_eq!(grade.additions, vec!["covers the main idea"]);
        assert_eq!(grade.corrections, vec!["missed the second point"]);
        assert!((grade.confidence - 0.8).abs() < 0.001);
    }
}
