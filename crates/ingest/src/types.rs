#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDocument {
    pub title: String,
    pub topics: Vec<ParsedTopic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTopic {
    pub title: String,
    pub parent_index: Option<usize>,
    pub sections: Vec<ParsedSection>,
    pub role: study_core::TopicRole,
    pub include_in_study: bool,
    pub is_core: bool,
}

impl ParsedTopic {
    pub fn new(title: String, parent_index: Option<usize>) -> Self {
        let (role, include_in_study, is_core) = crate::section_classify::default_topic_classification();
        Self {
            title,
            parent_index,
            sections: Vec::new(),
            role,
            include_in_study,
            is_core,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSection {
    pub text: String,
    pub page_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDraft {
    pub topic_index: usize,
    pub position: i32,
    pub text: String,
    pub token_count: i32,
    pub page_ref: Option<String>,
}