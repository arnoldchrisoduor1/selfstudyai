//! Deterministic topic / section roles for ingest and reclassification.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TopicRole {
    #[default]
    Core,
    Front,
    Exercises,
    Solutions,
    Appendix,
    Back,
}

impl TopicRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Front => "front",
            Self::Exercises => "exercises",
            Self::Solutions => "solutions",
            Self::Appendix => "appendix",
            Self::Back => "back",
        }
    }

    pub fn parse(value: &str) -> Result<Self, &'static str> {
        match value.trim().to_ascii_lowercase().as_str() {
            "core" => Ok(Self::Core),
            "front" => Ok(Self::Front),
            "exercises" => Ok(Self::Exercises),
            "solutions" => Ok(Self::Solutions),
            "appendix" => Ok(Self::Appendix),
            "back" => Ok(Self::Back),
            _ => Err("unknown topic role"),
        }
    }

    pub fn include_in_study_by_default(self) -> bool {
        matches!(
            self,
            Self::Core | Self::Exercises | Self::Appendix
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicOutlineRow {
    pub title: String,
    pub parent_index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassifiedTopic {
    pub role: TopicRole,
    pub include_in_study: bool,
    pub is_core: bool,
}

/// Classify topic roles from titles, optional first-section text, then parent inheritance.
pub fn classify_topic_tree(
    rows: &[TopicOutlineRow],
    section_snippets: Option<&[String]>,
) -> Vec<ClassifiedTopic> {
    let mut out: Vec<ClassifiedTopic> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let mut role = classify_title(&row.title);
            if let Some(snippets) = section_snippets {
                if let Some(text) = snippets.get(index) {
                    if page_text_signals_front(text) {
                        role = TopicRole::Front;
                    }
                }
            }
            classified_from_role(role)
        })
        .collect();

    for index in 0..out.len() {
        if let Some(parent) = rows[index].parent_index {
            let parent_role = out.get(parent).map(|c| c.role).unwrap_or(TopicRole::Core);
            let child_role = out[index].role;
            if parent_role == TopicRole::Front
                && !matches!(
                    child_role,
                    TopicRole::Exercises | TopicRole::Solutions | TopicRole::Appendix
                )
            {
                out[index] = classified_from_role(TopicRole::Front);
            }
            if parent_role == TopicRole::Back
                && child_role == TopicRole::Core
            {
                out[index] = classified_from_role(TopicRole::Back);
            }
            if parent_role == TopicRole::Solutions && child_role == TopicRole::Core {
                out[index] = classified_from_role(TopicRole::Solutions);
            }
        }
    }

    out
}

fn classified_from_role(role: TopicRole) -> ClassifiedTopic {
    ClassifiedTopic {
        role,
        include_in_study: role.include_in_study_by_default(),
        is_core: false,
    }
}

pub fn classify_title(title: &str) -> TopicRole {
    let trimmed = title.trim();
    let lower = trimmed.to_ascii_lowercase();

    if lower == "front matter" {
        return TopicRole::Front;
    }

    if title_is_exercises(&lower) {
        return TopicRole::Exercises;
    }
    if title_is_solutions(&lower) {
        return TopicRole::Solutions;
    }
    if lower.starts_with("appendix") {
        return TopicRole::Appendix;
    }
    if title_is_front(&lower) {
        return TopicRole::Front;
    }
    if title_is_back(&lower) {
        return TopicRole::Back;
    }

    TopicRole::Core
}

fn title_is_front(lower: &str) -> bool {
    const HEADS: &[&str] = &[
        "cover",
        "title page",
        "copyright",
        "table of contents",
        "contents",
        "dedication",
        "foreword",
        "preface",
        "about this book",
        "how to contact us",
        "acknowledgment",
        "acknowledgement",
        "conventions used",
        "using code examples",
        "o'reilly online learning",
        "safari",
        "code examples",
        "other resources",
        "conventions used in this book",
    ];
    HEADS.iter().any(|head| lower.starts_with(head))
}

fn title_is_back(lower: &str) -> bool {
    const HEADS: &[&str] = &[
        "index",
        "about the author",
        "about the authors",
        "colophon",
        "bibliography",
        "references",
        "glossary",
        "thank you",
    ];
    HEADS.iter().any(|head| lower.starts_with(head))
}

fn title_is_exercises(lower: &str) -> bool {
    matches!(lower, "exercise" | "exercises" | "problems" | "questions")
        || lower.ends_with(" exercises")
        || lower.ends_with(" problems")
        || lower.contains("end-of-chapter exercise")
}

fn title_is_solutions(lower: &str) -> bool {
    lower.contains("exercise solutions")
        || lower.contains("answers to exercises")
        || lower == "solutions"
        || lower.starts_with("solutions to")
}

pub fn page_text_signals_front(text: &str) -> bool {
    let sample: String = text.chars().take(4000).collect();
    let upper = sample.to_ascii_uppercase();
    (upper.contains("ISBN") && sample.chars().any(|c| c.is_ascii_digit()))
        || sample.contains('©')
        || upper.contains("ALL RIGHTS RESERVED")
        || upper.contains("PRINTED IN")
        || upper.contains("LIBRARY OF CONGRESS")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_exercises_suffix_is_exercises_role() {
        assert_eq!(classify_title("Chapter 3 Exercises"), TopicRole::Exercises);
        assert_eq!(classify_title("End-of-chapter exercises"), TopicRole::Exercises);
    }

    #[test]
    fn preface_children_inherit_front() {
        let rows = vec![
            TopicOutlineRow {
                title: "Preface".into(),
                parent_index: None,
            },
            TopicOutlineRow {
                title: "The Machine Learning Tsunami".into(),
                parent_index: Some(0),
            },
        ];
        let classified = classify_topic_tree(&rows, None);
        assert_eq!(classified[0].role, TopicRole::Front);
        assert!(!classified[0].include_in_study);
        assert_eq!(classified[1].role, TopicRole::Front);
        assert!(!classified[1].include_in_study);
    }

    #[test]
    fn appendix_stays_study() {
        let rows = vec![TopicOutlineRow {
            title: "Appendix A. Linear Algebra".into(),
            parent_index: None,
        }];
        let classified = classify_topic_tree(&rows, None);
        assert_eq!(classified[0].role, TopicRole::Appendix);
        assert!(classified[0].include_in_study);
        assert!(!classified[0].is_core);
    }
}