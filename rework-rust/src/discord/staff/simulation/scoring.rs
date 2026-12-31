//! What an answer is worth, and what a whole session is
//! (`packages/shared/src/simulation/types.ts`). The reasons are saved and shown on the
//! dashboard: they stay in French.
use super::steps::Step;
use base_writing::format::rounded;

/// Kept when the sanction is right but not its length.
const PARTIAL_CREDIT: f64 = 0.5;
/// Past it, an answer is late.
const SLOW_MS: i32 = 60_000;
const SLOW_CREDIT: f64 = 0.8;

#[derive(Clone)]
pub struct Answer {
    pub action: String,
    pub mute_minutes: Option<i32>,
    /// Since the incident was posted.
    pub response_ms: i32,
}

pub struct Mark {
    pub is_correct: bool,
    /// The right sanction, for the wrong time.
    pub is_partial: bool,
    pub points: f64,
    pub is_slow: bool,
    pub reason: String,
}

pub fn mark(step: &Step, answer: &Answer) -> Mark {
    let expected = &step.expected;
    if answer.action != expected.action {
        let reason = format!(
            "Action attendue : {}, action choisie : {}.",
            expected.action, answer.action
        );
        return Mark {
            is_correct: false,
            is_partial: false,
            points: 0.0,
            is_slow: false,
            reason,
        };
    }
    let is_correct = has_right_length(step, answer);
    let is_slow = answer.response_ms > SLOW_MS;
    let mut points = step.most_points();
    if !is_correct {
        points *= PARTIAL_CREDIT;
    }
    if is_slow {
        points *= SLOW_CREDIT;
    }
    let reason = match (is_correct, is_slow) {
        (true, true) => "Bonne réaction, mais trop tardive.".to_owned(),
        (true, false) => "Réaction correcte.".to_owned(),
        (false, _) => format!(
            "Bonne sanction, mais durée inadaptée ({} min attendues).",
            expected.mute_minutes.unwrap_or_default()
        ),
    };
    Mark {
        is_correct,
        is_partial: !is_correct,
        points: rounded(points),
        is_slow,
        reason,
    }
}

fn has_right_length(step: &Step, answer: &Answer) -> bool {
    let Some(expected) = step.expected.mute_minutes else {
        return true;
    };
    let tolerance = step.expected.mute_tolerance_minutes.unwrap_or_default();
    answer
        .mute_minutes
        .is_some_and(|minutes| (f64::from(minutes) - expected).abs() <= tolerance)
}

#[derive(Default)]
pub struct Result {
    pub points: f64,
    pub most_points: f64,
    pub percent: i32,
    pub correct: i32,
    pub partial: i32,
    pub missed: i32,
    /// Over the steps answered only.
    pub average_ms: i32,
    /// The hints of the steps failed, each once.
    pub advice: Vec<String>,
}

/// `answers`: one for each step, `None` when it wasn't answered.
pub fn sum_up(steps: &[Step], answers: &[Option<Answer>]) -> Result {
    let mut result = Result::default();
    let mut waited = Vec::new();
    for (step, answer) in steps.iter().zip(answers) {
        let marked = answer.as_ref().map(|answer| mark(step, answer));
        result.most_points += step.most_points();
        result.points += marked.as_ref().map_or(0.0, |mark| mark.points);
        waited.extend(answer.as_ref().map(|answer| f64::from(answer.response_ms)));
        match marked {
            Some(mark) if mark.is_correct => {
                result.correct += 1;
                continue;
            }
            Some(mark) if mark.is_partial => result.partial += 1,
            _ => result.missed += 1,
        }
        let hint = step.hint.as_ref().filter(|hint| !hint.is_empty());
        if let Some(hint) = hint.filter(|hint| !result.advice.contains(hint)) {
            result.advice.push(hint.clone());
        }
    }
    if result.most_points > 0.0 {
        result.percent = rounded(result.points / result.most_points * 100.0) as i32;
    }
    if !waited.is_empty() {
        result.average_ms = rounded(waited.iter().sum::<f64>() / waited.len() as f64) as i32;
    }
    result
}
