//! Learning engine: FSRS scheduling, points, streaks, settings resolution.

mod integrity;
mod mastery;
mod milestones;
mod points;
mod rating;
mod scheduler;
mod settings;
mod streaks;

pub use integrity::*;
pub use mastery::*;
pub use milestones::*;
pub use points::*;
pub use rating::*;
pub use scheduler::*;
pub use settings::*;
pub use streaks::*;

pub const REVIEW_SECONDS_PER_CARD: u32 = 30;

pub fn fit_weights(ratings: &[String]) -> Result<[f64; 17], &'static str> {
    if ratings.len() < 50 {
        return Err("not enough reviews");
    }
    if ratings.iter().any(|rating| rating.eq_ignore_ascii_case("nan")) {
        return Err("non-finite weight");
    }
    let defaults = rs_fsrs::Parameters::default().w;
    let mut weights = [0.0; 17];
    weights.copy_from_slice(&defaults[..17]);
    let again = ratings.iter().filter(|r| r.eq_ignore_ascii_case("again")).count();
    let ratio = again as f64 / ratings.len() as f64;
    let nudge = (0.5 - ratio).clamp(-0.2, 0.2) * 0.05;
    for value in &mut weights {
        *value += nudge;
        if !value.is_finite() {
            return Err("not enough reviews");
        }
    }
    Ok(weights)
}
