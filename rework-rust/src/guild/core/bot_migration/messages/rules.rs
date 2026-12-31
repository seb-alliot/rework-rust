//! The articles of rules already written. In an embed each field is one; a plain text is
//! cut at its titles, for want of better.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{
    Reading,
    wording::{clean, first_emoji, text_of},
};
use crate::{
    findings::{Article, Entity, Finding, Payload},
    patterns::{BOLD_LINE, EMOJI, NUMBERED_LINE},
};
use base_discord::{requests::messages::Posted, server_content::server::Channel};
use base_writing::sent_values::{cut_text, length};

const MOST_ARTICLES: usize = 15;
const LONGEST_TITLE: usize = 100;
const LONGEST_TEXT: usize = 900;
/// A longer line in bold is a sentence, not a title.
const LONGEST_BOLD_TITLE: usize = 80;
const SHORTEST_TITLE: usize = 3;
/// A shorter message holds no rules.
const SHORTEST_MESSAGE: usize = 40;

pub fn inspect(reading: &Reading<'_>, channel: &Channel, history: &[Posted]) -> Option<Finding> {
    let mut articles: Vec<Article> = Vec::new();
    let mut place = "";
    let mut keep_longest = |found: Vec<Article>, found_in: &'static str| {
        if found.len() > articles.len() {
            articles = found;
            place = found_in;
        }
    };
    for message in history {
        for embed in &message.embeds {
            let fields = embed["fields"].as_array().map_or(&[][..], Vec::as_slice);
            if fields.len() >= 2 {
                let fields = fields.iter().take(MOST_ARTICLES).map(of_field);
                keep_longest(fields.collect(), "api.migration_rules_in_fields");
            }
            let found = articles_in(text_of(embed, "description"));
            keep_longest(found, "api.migration_rules_in_description");
        }
        if length(&message.content) > SHORTEST_MESSAGE {
            let found = articles_in(&message.content);
            keep_longest(found, "api.migration_rules_in_message");
        }
    }
    if articles.len() < 2 {
        return None;
    }
    articles.truncate(MOST_ARTICLES);
    for article in &mut articles {
        let emoji = article.emoji.take();
        article.emoji = emoji.filter(|emoji| reading.usable(emoji).is_some());
    }
    let count = articles.len();
    let place = t(place);
    Some(Finding {
        key: "rules.articles".to_string(),
        feature: "rules",
        title: tf("api.migration_rules_title", &[count]),
        detail: tf(
            "api.migration_rules_detail",
            &[channel.name.as_str(), &place],
        ),
        action: Some(tf("api.migration_rules_action", &[count])),
        entities: vec![Entity::from(channel)],
        payload: Some(Payload::Rules {
            channel_id: channel.id.clone(),
            articles,
        }),
        work: None,
    })
}

fn of_field(field: &serde_json::Value) -> Article {
    let name = text_of(field, "name");
    let text = clean(text_of(field, "value"), LONGEST_TEXT);
    Article {
        emoji: first_emoji(name).map(str::to_string),
        title: clean(name, LONGEST_TITLE),
        description: if text.is_empty() {
            clean(name, usize::MAX)
        } else {
            text
        },
    }
}

/// An article being read.
struct Draft {
    emoji: Option<String>,
    title: String,
    lines: Vec<String>,
}

impl Draft {
    /// One without a text says it all in its title.
    fn finished(self) -> Article {
        let text = self.lines.join("\n");
        let text = if text.is_empty() { &self.title } else { &text };
        Article {
            description: cut_text(text, LONGEST_TEXT).to_string(),
            emoji: self.emoji,
            title: self.title,
        }
    }
}

/// What comes before the first title belongs to no article.
fn articles_in(text: &str) -> Vec<Article> {
    let mut drafts: Vec<Draft> = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(draft) = title_in(line) {
            drafts.push(draft);
        } else if let Some(draft) = drafts.last_mut() {
            draft.lines.push(line.to_string());
        }
    }
    drafts
        .into_iter()
        .map(Draft::finished)
        .filter(|article| length(&article.title) >= SHORTEST_TITLE)
        .collect()
}

/// The two forms of nearly all the rules written by hand: « 3. No spam », or a line in
/// bold. An emoji may come first.
fn title_in(line: &str) -> Option<Draft> {
    let emoji = EMOJI.find(line).filter(|found| found.start() == 0);
    let rest = emoji.map_or(line, |found| line[found.end()..].trim());
    let emoji = emoji.map(|found| found.as_str().to_string());
    if let Some(found) = NUMBERED_LINE.captures(rest) {
        return Some(Draft {
            emoji,
            title: clean(&found[1], LONGEST_TITLE),
            lines: Vec::new(),
        });
    }
    let found = BOLD_LINE.captures(rest)?;
    let title = clean(&found[1], usize::MAX);
    if length(&title) > LONGEST_BOLD_TITLE {
        return None;
    }
    let after = found[2].trim();
    Some(Draft {
        emoji,
        title,
        lines: (!after.is_empty())
            .then(|| after.to_string())
            .into_iter()
            .collect(),
    })
}
