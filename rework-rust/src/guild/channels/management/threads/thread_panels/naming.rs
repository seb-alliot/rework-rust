//! How the thread of a panel is named, and the message it starts with
//! (`packages/shared/src/threadPanel`).
use runique::{
    prelude::{DateTime, Utc},
    translation::Lang,
};

use super::applied::PanelButton;
use base_writing::sent_values::{cut_text, length};

const LONGEST_NAME: usize = 100;
/// What Discord takes in a message.
const LONGEST_MESSAGE: usize = 2000;
const NUMBER: &str = "{count}";

pub struct Named<'a> {
    pub title: &'a str,
    /// The name the server sees.
    pub shown_name: &'a str,
    pub username: &'a str,
    /// Which thread of the button it is.
    pub number: u64,
    pub now: DateTime<Utc>,
    pub lang: Lang,
}

/// An answer of the form, under the label of its question.
pub struct Answer<'a> {
    pub label: &'a str,
    pub value: &'a str,
}

impl PanelButton {
    /// Whether its threads show their number.
    pub fn is_numbered(&self) -> bool {
        self.name_template.contains(NUMBER) || self.starter_message.contains(NUMBER)
    }

    /// On a single line; the title, else the member, when the template says nothing.
    pub fn thread_name(&self, named: &Named<'_>) -> String {
        let day = match named.lang {
            Lang::Fr => named.now.format("%d/%m/%Y"),
            _ => named.now.format("%-m/%-d/%Y"),
        };
        let filled = self
            .name_template
            .replace("{title}", named.title)
            .replace("{user}", named.shown_name)
            .replace("{username}", named.username)
            .replace(NUMBER, &named.number.to_string())
            .replace("{date}", &day.to_string());
        let written = [filled.as_str(), named.title];
        let name = written.into_iter().find(|name| !name.trim().is_empty());
        let words = name.unwrap_or(named.shown_name).split_whitespace();
        cut_text(&words.collect::<Vec<_>>().join(" "), LONGEST_NAME).to_string()
    }

    /// The message a thread starts with. `{user}` is a mention there: it is what lets the
    /// member in a private thread. The roles to notify come last, and are never cut.
    pub fn first_message(
        &self,
        member_id: &str,
        title: &str,
        answers: &[Answer<'_>],
        number: u64,
    ) -> String {
        let answers = written(answers);
        let template = match self.starter_message.as_str() {
            "" if answers.is_empty() => "{user}",
            "" => "{user}\n\n{answers}",
            own => own,
        };
        let message = template
            .replace("{user}", &format!("<@{member_id}>"))
            .replace("{title}", title)
            .replace("{answers}", &answers)
            .replace(NUMBER, &number.to_string());

        let roles = self.mention_role_ids.iter();
        let roles: Vec<String> = roles.map(|id| format!("<@&{id}>")).collect();
        let roles = if roles.is_empty() {
            String::new()
        } else {
            format!("\n\n{}", roles.join(" "))
        };
        let room = LONGEST_MESSAGE.saturating_sub(length(&roles));
        format!("{}{roles}", cut_text(&message, room))
    }
}

/// The answers in Markdown, without those left empty.
fn written(answers: &[Answer<'_>]) -> String {
    let given = answers.iter().filter_map(|answer| {
        let value = answer.value.trim();
        (!value.is_empty()).then(|| format!("**{}**\n{value}", answer.label))
    });
    given.collect::<Vec<_>>().join("\n\n")
}
