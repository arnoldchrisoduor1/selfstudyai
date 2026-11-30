use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::QuestionsError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchHit {
    pub url: String,
    pub title: String,
    pub excerpt: String,
}

#[async_trait]
pub trait WebSearchProvider: Send + Sync {
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<WebSearchHit>, QuestionsError>;
}

pub struct MockWebSearchProvider {
    hits: Vec<WebSearchHit>,
}

impl MockWebSearchProvider {
    pub fn new() -> Self {
        Self {
            hits: vec![WebSearchHit {
                url: "https://example.com/osmosis".into(),
                title: "Osmosis overview".into(),
                excerpt: "Osmosis is the movement of water across a semipermeable membrane.".into(),
            }],
        }
    }

    pub fn with_hits(hits: Vec<WebSearchHit>) -> Self {
        Self { hits }
    }
}

impl Default for MockWebSearchProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl WebSearchProvider for MockWebSearchProvider {
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<WebSearchHit>, QuestionsError> {
        let q = query.to_lowercase();
        let mut hits: Vec<_> = self
            .hits
            .iter()
            .filter(|h| {
                let title = h.title.to_lowercase();
                let excerpt = h.excerpt.to_lowercase();
                title.contains(&q)
                    || excerpt.contains(&q)
                    || q.split_whitespace().any(|w| {
                        w.len() > 2 && (title.contains(w) || excerpt.contains(w))
                    })
            })
            .cloned()
            .collect();
        // Never fall back to unrelated canned hits (old osmosis default).
        // Echo the study query so online mode stays on-subject without a real search API.
        if hits.is_empty() {
            let label = {
                let trimmed = query.trim();
                if trimmed.is_empty() {
                    "study topic"
                } else {
                    trimmed
                }
            };
            let excerpt = format!(
                "Study overview for: {label}. Cover core definitions, mechanisms, trade-offs, and practical examples for this subject."
            );
            let excerpt = if excerpt.chars().count() > 400 {
                excerpt.chars().take(400).collect()
            } else {
                excerpt
            };
            hits = vec![WebSearchHit {
                url: "https://example.com/study".into(),
                title: format!("{label} — study overview"),
                excerpt,
            }];
        }
        hits.truncate(limit.max(1));
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_echoes_unmatched_query_instead_of_osmosis() {
        let mock = MockWebSearchProvider::new();
        let hits = mock
            .search("Data Intensive Distributed Systems replication", 3)
            .await
            .expect("search");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].title.contains("Data Intensive"));
        assert!(hits[0].excerpt.contains("Data Intensive"));
        assert!(!hits[0].excerpt.to_lowercase().contains("osmosis"));
    }

    #[tokio::test]
    async fn mock_keeps_osmosis_when_query_matches() {
        let mock = MockWebSearchProvider::new();
        let hits = mock.search("osmosis", 3).await.expect("search");
        assert_eq!(hits[0].url, "https://example.com/osmosis");
    }
}

/// Generic HTTP web search. Expects JSON `{ "results": [ { "url", "title", "excerpt" } ] }`.
pub struct HttpWebSearchProvider {
    endpoint: String,
    api_key: Option<String>,
    client: reqwest::Client,
}

impl HttpWebSearchProvider {
    pub fn new(endpoint: String, api_key: Option<String>) -> Result<Self, QuestionsError> {
        let endpoint = endpoint.trim().to_owned();
        if endpoint.is_empty() {
            return Err(QuestionsError::Invalid("endpoint required"));
        }
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|e| QuestionsError::WebSearch(e.to_string()))?;
        Ok(Self {
            endpoint,
            api_key,
            client,
        })
    }
}

#[derive(Debug, Deserialize)]
struct HttpSearchResponse {
    results: Vec<WebSearchHit>,
}

#[async_trait]
impl WebSearchProvider for HttpWebSearchProvider {
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<WebSearchHit>, QuestionsError> {
        let mut req = self.client.get(&self.endpoint).query(&[
            ("q", query),
            ("limit", &limit.to_string()),
        ]);
        if let Some(key) = &self.api_key {
            req = req.bearer_auth(key);
        }
        let response = req
            .send()
            .await
            .map_err(|e| QuestionsError::WebSearch(e.to_string()))?;
        if !response.status().is_success() {
            return Err(QuestionsError::WebSearch(format!(
                "status {}",
                response.status()
            )));
        }
        let body: HttpSearchResponse = response
            .json()
            .await
            .map_err(|e| QuestionsError::WebSearch(e.to_string()))?;
        let mut results = body.results;
        results.truncate(limit.max(1));
        // Never store full pages — excerpts only (caller responsibility; we truncate here).
        for hit in &mut results {
            if hit.excerpt.chars().count() > 400 {
                hit.excerpt = hit.excerpt.chars().take(400).collect();
            }
        }
        Ok(results)
    }
}
