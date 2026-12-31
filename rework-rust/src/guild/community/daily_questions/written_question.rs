//! What a question may be: its text, its choices and the answers it accepts. The bot
//! holds those the members suggest to the same rules (`dailyQuestionRules.ts`).
use base_writing::{format::without_accents, sent_values::length};
use form_shared::once_each;

pub const LONGEST_PROMPT: usize = 1000;
pub const LONGEST_ANSWER: usize = 200;
const MOST_ANSWERS: usize = 10;
/// A row of buttons on Discord, and the label of one.
const MOST_CHOICES: usize = 5;
const LONGEST_CHOICE: usize = 80;

/// What is wrong with a question, by the part at fault.
#[derive(Clone, Copy)]
pub enum Fault {
    Prompt,
    Choices,
    Answers,
}

impl Fault {
    /// The text that says it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Prompt => "api.qotd_prompt_invalid",
            Self::Choices => "api.qotd_choices_invalid",
            Self::Answers => "api.qotd_answer_invalid",
        }
    }
}

pub struct WrittenQuestion {
    pub prompt: String,
    /// Empty for a free answer.
    pub choices: Vec<String>,
    /// Empty when taking part is enough.
    pub answers: Vec<String>,
}

impl WrittenQuestion {
    pub fn read<'a>(
        prompt: &str,
        choices: impl Iterator<Item = &'a str>,
        answers: impl Iterator<Item = &'a str>,
    ) -> Result<Self, Fault> {
        let prompt = prompt.trim();
        if prompt.is_empty() || length(prompt) > LONGEST_PROMPT {
            return Err(Fault::Prompt);
        }
        let choices = lines(choices);
        let is_too_long = |choice: &String| length(choice) > LONGEST_CHOICE;
        if choices.len() == 1 || choices.len() > MOST_CHOICES || choices.iter().any(is_too_long) {
            return Err(Fault::Choices);
        }
        let mut answers = lines(answers);
        let is_too_long = |answer: &String| length(answer) > LONGEST_ANSWER;
        if answers.len() > MOST_ANSWERS || answers.iter().any(is_too_long) {
            return Err(Fault::Answers);
        }
        if !choices.is_empty() && !answers.is_empty() {
            // Nobody could give an answer that isn't one of the choices.
            let wanted: Vec<_> = answers.iter().map(|answer| compared(answer)).collect();
            let is_wanted = |choice: &&String| wanted.contains(&compared(choice));
            answers = choices.iter().filter(is_wanted).cloned().collect();
            if answers.is_empty() {
                return Err(Fault::Answers);
            }
        }
        Ok(Self {
            prompt: prompt.to_string(),
            choices,
            answers,
        })
    }
}

/// The texts that aren't blank, each once.
fn lines<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
    let written = sent.map(str::trim).filter(|line| !line.is_empty());
    once_each(written.map(str::to_string))
}

/// Whether `answer` is one of the `accepted` ones. Without any, taking part is enough.
pub fn is_right(answer: &str, accepted: &[String]) -> bool {
    let given = compared(answer);
    accepted.is_empty() || accepted.iter().any(|wanted| compared(wanted) == given)
}

/// An answer as the bot compares it: case, accents, spaces and the punctuation at its
/// end don't count.
fn compared(answer: &str) -> String {
    let answer = without_accents(answer);
    let words = answer.split_whitespace().collect::<Vec<_>>().join(" ");
    words
        .trim_end_matches([' ', '.', '!', '?', ';', ','])
        .to_string()
}
