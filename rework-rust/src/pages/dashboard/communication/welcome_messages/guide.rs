//! The words a message can hold, with an example of each.
use runique::prelude::*;

use super::Tab;
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The member the examples are written for, as the bot would fill a message.
#[derive(Serialize)]
pub(super) struct Example {
    user: &'static str,
    pub(super) name: &'static str,
    server: &'static str,
    pub(super) member_count: &'static str,
    pub(super) boost_count: &'static str,
    /// As the card under a message writes them.
    initials: &'static str,
    name_on_card: &'static str,
    pub(super) server_on_card: &'static str,
    /// Who says the message.
    sender: &'static str,
    /// The words a message may hold, with what stands for each.
    words: [(&'static str, &'static str); 6],
}

pub(super) const EXAMPLE: Example = Example {
    user: "@JeanDupont",
    name: "JeanDupont",
    server: "Kotbo Server",
    member_count: "1,234",
    boost_count: "18",
    initials: "JD",
    name_on_card: "JEANDUPONT",
    server_on_card: "KOTBO SERVER",
    sender: "Kotbo",
    words: [
        ("user", "@JeanDupont"),
        ("username", "JeanDupont"),
        ("displayName", "JeanDupont"),
        ("server", "Kotbo Server"),
        ("memberCount", "1,234"),
        ("boostCount", "18"),
    ],
};

/// What the tab reminds of, above its form.
#[derive(Serialize)]
pub(super) struct Guide {
    title: String,
    description: String,
    words: Vec<Word>,
}

/// A word a message may hold, with what the bot writes in its place.
#[derive(Serialize)]
struct Word {
    code: &'static str,
    means: String,
}

fn placeholder_word(code: &'static str, means: &str) -> Word {
    Word {
        code,
        means: text(means),
    }
}

impl Guide {
    pub(super) fn of(tab: Tab) -> Self {
        if tab == Tab::AutoRoles {
            return Self {
                title: text("announcements_guide_autorole_title"),
                description: text("announcements_guide_autorole_desc"),
                words: Vec::new(),
            };
        }
        let mut words = vec![
            placeholder_word("{user}", "announcements_var_user"),
            placeholder_word("{username}", "announcements_var_username"),
            placeholder_word("{server}", "announcements_var_server"),
        ];
        words.push(if tab == Tab::Thread {
            placeholder_word("{displayName}", "announcements_var_display_name")
        } else {
            placeholder_word("{memberCount}", "announcements_var_member_count")
        });
        if tab == Tab::Boost {
            words.push(placeholder_word(
                "{boostCount}",
                "announcements_var_boost_count",
            ));
        }
        Self {
            title: text("announcements_guide_variables_title"),
            description: text("announcements_guide_variables_desc"),
            words,
        }
    }
}
