//! The series the page lists, with their questions.
use runique::{chrono_tz::Tz, prelude::*};

use super::bot_answers::{Question, Series};
use tools::writing::{
    local_dates::{DatedText, LocalDate, Written},
    translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct SeriesCard {
    id: String,
    name: String,
    /// `None` for a series that is paused.
    next: Option<DatedText>,
    delete_question: String,
    questions: Vec<ShownQuestion>,
}

#[derive(Serialize)]
struct ShownQuestion {
    id: String,
    prompt: String,
    /// Its state, who wrote it, how many answered, its choices and its answers.
    facts: String,
    /// A member suggested it: it waits for the staff.
    is_suggested: bool,
}

impl SeriesCard {
    pub(super) fn of(series: Series, zone: &Tz) -> Self {
        let next = series.enabled.then(|| {
            let said = text_with("qotd_next", &[("when", "{date}")]);
            let date = LocalDate::of(&series.next_run_at, Written::DayAndTime, zone);
            DatedText::said(&said, date)
        });
        Self {
            next,
            delete_question: text_with("qotd_delete_series_hint", &[("name", &series.name)]),
            questions: series
                .questions
                .into_iter()
                .map(ShownQuestion::of)
                .collect(),
            id: series.id,
            name: series.name,
        }
    }
}

impl ShownQuestion {
    fn of(question: Question) -> Self {
        let status = match question.status.as_str() {
            "PENDING" => "qotd_status_pending",
            "OPEN" => "qotd_status_open",
            "REVEALED" => "qotd_status_revealed",
            _ => "qotd_status_queued",
        };
        let mut facts = vec![text(status)];
        facts.extend(question.author_name.filter(|name| !name.is_empty()));
        if matches!(question.status.as_str(), "OPEN" | "REVEALED") {
            let count = question.response_count.to_string();
            facts.push(text_with("qotd_responses", &[("count", &count)]));
        }
        if !question.choices.is_empty() {
            facts.push(question.choices.join(", "));
        }
        if !question.answers.is_empty() {
            facts.push(format!("✓ {}", question.answers.join(", ")));
        }
        Self {
            id: question.id,
            prompt: question.prompt,
            facts: facts.join(" · "),
            is_suggested: question.status == "PENDING",
        }
    }
}
