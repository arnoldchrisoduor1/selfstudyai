//! Mastered rule, knowledge score, achieved retention, and readiness bands.

pub fn is_mastered(state: &str, stability: f64, latest_score: Option<f64>, good_below: f64) -> bool {
    // Attempt scores are stored as f32. 0.95f32 widens to a value just under 0.95.
    state == "review"
        && stability >= 21.0
        && latest_score.is_some_and(|score| score + 1e-6 >= good_below)
}

pub fn knowledge_score(accuracy: Option<f64>, mastery: Option<f64>, gold: Option<f64>) -> u32 {
    let mut parts = Vec::new();
    if let Some(value) = accuracy {
        parts.push((0.4, value));
    }
    if let Some(value) = mastery {
        parts.push((0.4, value));
    }
    if let Some(value) = gold {
        parts.push((0.2, value));
    }
    if parts.is_empty() {
        return 0;
    }
    let weight: f64 = parts.iter().map(|(item, _)| item).sum();
    let weighted: f64 = parts.iter().map(|(item, value)| item / weight * value).sum();
    if !weighted.is_finite() {
        return 0;
    }
    (1000.0 * weighted).round().clamp(0.0, 1000.0) as u32
}

pub fn knowledge_band(score: u32) -> &'static str {
    if score < 600 {
        "building"
    } else if score < 800 {
        "steady"
    } else {
        "strong"
    }
}

pub fn retention_share(ratings: &[String]) -> f64 {
    if ratings.is_empty() {
        return 0.0;
    }
    let kept = ratings
        .iter()
        .filter(|rating| rating.as_str() == "good" || rating.as_str() == "easy")
        .count();
    kept as f64 / ratings.len() as f64
}

pub fn readiness_percent(attempt_pct: Option<f64>, mastery_pct: Option<f64>) -> i32 {
    let value = match (attempt_pct, mastery_pct) {
        (Some(attempt), Some(mastery)) => 0.5 * attempt + 0.5 * mastery,
        (Some(attempt), None) => attempt,
        (None, Some(mastery)) => mastery,
        (None, None) => 0.0,
    };
    value.round().clamp(0.0, 100.0) as i32
}

pub fn readiness_band(readiness: i32) -> &'static str {
    if readiness < 60 {
        "building"
    } else if readiness < 80 {
        "stable"
    } else {
        "strong"
    }
}

pub fn mastery_status(pct: i32, cards: i64) -> &'static str {
    if cards == 0 {
        return "review";
    }
    if pct >= 80 {
        "strong"
    } else if pct >= 60 {
        "stable"
    } else {
        "review"
    }
}

pub fn stability_band(mean: Option<f64>) -> &'static str {
    match mean {
        Some(value) if value >= 21.0 => "strong",
        Some(value) if value >= 7.0 => "stable",
        _ => "review",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mastered_requires_review_stability_and_score() {
        assert!(is_mastered("review", 21.0, Some(0.95), 0.95));
        assert!(is_mastered("review", 21.0, Some(0.95f32 as f64), 0.95));
        assert!(!is_mastered("review", 20.0, Some(1.0), 0.95));
        assert!(!is_mastered("learning", 40.0, Some(1.0), 0.95));
        assert!(!is_mastered("review", 21.0, None, 0.95));
    }

    #[test]
    fn knowledge_score_renormalizes() {
        assert_eq!(knowledge_score(Some(1.0), Some(1.0), Some(1.0)), 1000);
        assert_eq!(knowledge_band(1000), "strong");
        assert_eq!(knowledge_score(None, Some(0.5), None), 500);
        assert_eq!(knowledge_score(None, None, None), 0);
        assert_eq!(knowledge_band(0), "building");
        assert_eq!(knowledge_score(None, None, Some(1.0)), 1000);
        let now = knowledge_score(Some(1.0), Some(1.0), Some(1.0));
        let then = knowledge_score(Some(0.988), Some(1.0), Some(1.0));
        assert_eq!(now - then, 5);
    }

    #[test]
    fn retention_share_counts_good_and_easy() {
        let ratings = ["good", "easy", "good", "again"]
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert!((retention_share(&ratings) - 0.75).abs() < 1e-9);
        assert_eq!(retention_share(&[]), 0.0);
    }

    #[test]
    fn readiness_mixes_attempt_and_mastery() {
        assert_eq!(readiness_percent(Some(80.0), Some(96.0)), 88);
        assert_eq!(readiness_percent(None, None), 0);
        assert_eq!(readiness_band(0), "building");
        assert_eq!(readiness_band(88), "strong");
    }
}
