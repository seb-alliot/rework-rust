//! What the responses to a form say, question by question.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::responses::{Question, Submission, answer_text};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// The written answers shown for a question: the file has them all.
const MOST_WRITTEN: usize = 100;
/// As many as `custom_forms.css` has.
const COLORS: usize = 6;

/// As `components/custom_forms/statistics.html` takes it.
#[derive(Serialize)]
pub struct Statistics {
    /// When some of the responses could not be read.
    warning: Option<String>,
    questions: Vec<Summary>,
}

/// One of `options`, `figures` and `written`.
#[derive(Serialize)]
struct Summary {
    label: String,
    count: String,
    options: Vec<Picked>,
    figures: Vec<Figure>,
    written: Vec<String>,
}

#[derive(Serialize)]
struct Picked {
    name: String,
    count: usize,
    /// In percent of the most picked.
    width: f64,
    color: usize,
}

#[derive(Serialize)]
struct Figure {
    label: String,
    value: String,
}

impl Statistics {
    pub fn of(questions: &[&Question], responses: &[Submission], total: usize) -> Self {
        Self {
            warning: (responses.len() < total).then(|| {
                text_with(
                    "cfr_stats_partial",
                    &[
                        ("count", &responses.len().to_string()),
                        ("total", &total.to_string()),
                    ],
                )
            }),
            questions: questions
                .iter()
                .map(|question| {
                    let answers: Vec<&Value> = responses
                        .iter()
                        .filter_map(|one| one.answer(&question.id))
                        .collect();
                    Summary::of(question, &answers)
                })
                .collect(),
        }
    }
}

impl Summary {
    fn of(question: &Question, answers: &[&Value]) -> Self {
        let mut summary = Self {
            label: question.label.clone(),
            count: text_with("cfr_responses", &[("count", &answers.len().to_string())]),
            options: Vec::new(),
            figures: Vec::new(),
            written: Vec::new(),
        };
        let has_options = !question.options.is_empty()
            || ["multiple_choice", "dropdown", "checkboxes"].contains(&question.kind.as_str());
        if has_options {
            summary.options = picked_options(&question.options, answers);
        } else if question.kind == "number" {
            summary.figures = figures(answers);
        } else {
            summary.written = answers
                .iter()
                .take(MOST_WRITTEN)
                .map(|answer| answer_text(answer))
                .collect();
        }
        summary
    }
}

/// The options of the question, then those answered before they were taken away.
fn picked_options(options: &[String], answers: &[&Value]) -> Vec<Picked> {
    let mut counts: Vec<(String, usize)> = options.iter().map(|name| (name.clone(), 0)).collect();
    let each = answers.iter().flat_map(|answer| match answer {
        Value::Array(all) => all.iter().map(answer_text).collect(),
        one => vec![answer_text(one)],
    });
    for name in each {
        match counts.iter_mut().find(|(known, _)| *known == name) {
            Some((_, count)) => *count += 1,
            None => counts.push((name, 1)),
        }
    }
    let most = counts.iter().map(|(_, count)| *count).max().unwrap_or(0);
    counts
        .into_iter()
        .enumerate()
        .map(|(at, (name, count))| Picked {
            name,
            count,
            width: 100.0 * count as f64 / most.max(1) as f64,
            color: at % COLORS,
        })
        .collect()
}

fn figures(answers: &[&Value]) -> Vec<Figure> {
    let numbers: Vec<f64> = answers
        .iter()
        .filter_map(|answer| answer_text(answer).trim().parse().ok())
        .collect();
    let sum: f64 = numbers.iter().sum();
    let average = (100.0 * sum / numbers.len().max(1) as f64).round() / 100.0;
    let lowest = numbers.iter().copied().reduce(f64::min).unwrap_or(0.0);
    let highest = numbers.iter().copied().reduce(f64::max).unwrap_or(0.0);
    [
        ("cfr_average", average),
        ("cfr_min", lowest),
        ("cfr_max", highest),
    ]
    .map(|(name, value)| Figure {
        label: text(name),
        value: value.to_string(),
    })
    .into()
}
