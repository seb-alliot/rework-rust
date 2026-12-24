//! What the bot answers about a quiz.
use runique::prelude::*;

use super::page_content::{Asked, Choice, letter};

/// What `guild::events::public_quiz` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) guild_name: String,
    pub(super) guild_icon: Option<String>,
    pub(super) event: Event,
    pub(super) total_questions: usize,
    pub(super) current: Option<Question>,
    pub(super) previous: Option<Previous>,
    pub(super) leaderboard: Vec<Leader>,
}

#[derive(Deserialize)]
pub(super) struct Event {
    pub(super) title: String,
    pub(super) status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Question {
    id: String,
    pub(super) number: usize,
    pub(super) text: String,
    options: Vec<String>,
    image_url: Option<String>,
    /// The place of the visitor's own.
    my_answer: Option<usize>,
}

/// The question before, with the right answer.
#[derive(Deserialize)]
pub(super) struct Previous {
    pub(super) text: String,
    pub(super) answer: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Leader {
    pub(super) name: Option<String>,
    pub(super) score: i64,
}

impl Question {
    pub(super) fn asked(self) -> Asked {
        let choices = self.options.into_iter().enumerate();
        let picked = self.my_answer;
        Asked {
            is_answered: picked.is_some(),
            options: choices
                .map(|(place, text)| Choice {
                    letter: letter(place),
                    text,
                    is_picked: picked == Some(place),
                })
                .collect(),
            id: self.id,
            text: self.text,
            image: self.image_url.filter(|image| !image.is_empty()),
        }
    }
}
