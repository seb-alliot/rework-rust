//! The rules ready to be published. Their texts are in the language of the server: they
//! go to Discord, once the member wrote them again as they like.
use crate::server_language::ServerLanguage;
use forms_server_settings::RULES;

pub struct Article {
    pub name: &'static str,
    pub emoji: &'static str,
    pub title: String,
    pub description: String,
    /// Whether it is ticked at first.
    pub is_usual: bool,
}

/// In the order of `RULES`: the names of the texts, the emoji, whether it is usual.
const ARTICLES: [(&str, &str, bool); RULES.len()] = [
    ("respect", "🤝", true),
    ("spam", "🔇", true),
    ("pub", "📢", true),
    ("nsfw", "🚫", true),
    ("channels", "🗂️", true),
    ("privacy", "🔒", false),
    ("staff", "🛡️", false),
    ("tos", "📜", false),
];

pub fn articles(language: ServerLanguage) -> Vec<Article> {
    RULES
        .into_iter()
        .zip(ARTICLES)
        .map(|(name, (texts, emoji, is_usual))| Article {
            name,
            emoji,
            title: language.text(&format!("bot_rule_{texts}_title")),
            description: language.text(&format!("bot_rule_{texts}_desc")),
            is_usual,
        })
        .collect()
}

pub fn emoji_of(name: &str) -> &'static str {
    let rank = RULES.iter().position(|rule| *rule == name);
    rank.map_or("", |rank| ARTICLES[rank].1)
}
