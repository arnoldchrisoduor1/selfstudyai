use study_core::{classify_topic_tree, TopicOutlineRow, TopicRole};

use crate::types::ParsedTopic;

pub fn classify_document_topics(topics: &mut [ParsedTopic]) {
    let rows: Vec<TopicOutlineRow> = topics
        .iter()
        .map(|topic| TopicOutlineRow {
            title: topic.title.clone(),
            parent_index: topic.parent_index,
        })
        .collect();
    let snippets: Vec<String> = topics
        .iter()
        .map(|topic| {
            topic
                .sections
                .first()
                .map(|section| section.text.clone())
                .unwrap_or_default()
        })
        .collect();
    let classified = classify_topic_tree(&rows, Some(&snippets));
    for (topic, class) in topics.iter_mut().zip(classified.into_iter()) {
        topic.role = class.role;
        topic.include_in_study = class.include_in_study;
        topic.is_core = class.is_core;
    }
}

pub fn default_topic_classification() -> (TopicRole, bool, bool) {
    (TopicRole::Core, true, false)
}