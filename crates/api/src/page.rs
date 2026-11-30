use axum::extract::Query;
use serde::Deserialize;
use study_core::Page;

use crate::error::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageQuery {
    pub limit: u32,
    pub offset: u32,
}

#[derive(Debug, Deserialize)]
pub struct PageParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl PageQuery {
    pub fn parse(limit: Option<i64>, offset: Option<i64>) -> Result<Self, ApiError> {
        let limit = limit.unwrap_or(50);
        let offset = offset.unwrap_or(0);
        if limit < 1 || offset < 0 {
            return Err(ApiError::Invalid(
                "limit must be >= 1 and offset must be >= 0",
            ));
        }
        let limit = u32::try_from(limit).unwrap_or(u32::MAX).min(100);
        let offset = u32::try_from(offset).unwrap_or(u32::MAX);
        Ok(Self { limit, offset })
    }

    pub fn fetch_limit(self) -> u32 {
        self.limit.saturating_add(1)
    }
}

pub fn page_from_rows<T>(query: PageQuery, mut rows: Vec<T>) -> Page<T> {
    let has_more = rows.len() > query.limit as usize;
    if has_more {
        rows.truncate(query.limit as usize);
    }
    Page {
        items: rows,
        limit: query.limit,
        offset: query.offset,
        has_more,
    }
}

pub async fn page_query(Query(params): Query<PageParams>) -> Result<PageQuery, ApiError> {
    PageQuery::parse(params.limit, params.offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_above_max_clamps_to_100() {
        let query = PageQuery::parse(Some(500), Some(0)).unwrap();
        assert_eq!(query.limit, 100);
        assert_eq!(query.offset, 0);
    }

    #[test]
    fn defaults_are_50_and_0() {
        let query = PageQuery::parse(None, None).unwrap();
        assert_eq!(query.limit, 50);
        assert_eq!(query.offset, 0);
    }

    #[test]
    fn zero_limit_and_negative_offset_are_invalid() {
        assert!(PageQuery::parse(Some(0), Some(0)).is_err());
        assert!(PageQuery::parse(Some(10), Some(-1)).is_err());
    }

    #[test]
    fn extra_row_sets_has_more() {
        let page = page_from_rows(PageQuery { limit: 2, offset: 0 }, vec!["a", "b", "c"]);
        assert!(page.has_more);
        assert_eq!(page.items, vec!["a", "b"]);
        let empty = page_from_rows(PageQuery { limit: 2, offset: 0 }, Vec::<&str>::new());
        assert!(!empty.has_more);
        assert!(empty.items.is_empty());
    }
}
