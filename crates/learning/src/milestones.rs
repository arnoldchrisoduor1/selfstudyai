//! Next streak milestone thresholds.

pub const STREAK_MILESTONES: &[u32] = &[7, 14, 30, 60, 100];

/// Pass threshold for finished quiz sessions (mean attempt score).
pub const QUIZ_PASS_SCORE: f64 = 0.7;

pub fn next_streak_milestone(current: u32) -> Option<(u32, String)> {
    STREAK_MILESTONES
        .iter()
        .copied()
        .find(|day| *day > current)
        .map(|day| (day, format!("{day} days")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_threshold_skips_equal_and_past() {
        assert_eq!(next_streak_milestone(0), Some((7, "7 days".into())));
        assert_eq!(next_streak_milestone(12), Some((14, "14 days".into())));
        assert_eq!(next_streak_milestone(7), Some((14, "14 days".into())));
        assert_eq!(next_streak_milestone(14), Some((30, "30 days".into())));
        assert_eq!(next_streak_milestone(100), None);
        assert_eq!(next_streak_milestone(101), None);
    }
}
