//! What the express setup writes without asking, for `quick_setup.js`: the steps
//! `moderation` and `greeting` write the same.
use std::sync::LazyLock;

use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use guild_core::language::AVAILABLE;
use page_security_setup::levels;

const GREETING: &str = "dashboard.bot_greet_default_server";
/// The one a server has before anyone writes its own (`guild/welcome/messages.rs`).
const UNTOUCHED: &str = "bot.x6_welcome_default_welcome";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickSetup {
    /// The `filters` and the `raid` protection that each level sets.
    moderation: HashMap<&'static str, Protection>,
    /// The greeting to start from, by language of the server: it goes to Discord.
    greeting: HashMap<&'static str, String>,
    untouched_greetings: Vec<String>,
}

#[derive(Serialize)]
struct Protection {
    filters: Value,
    raid: Value,
}

/// The same for every server: made once.
static OFFERED: LazyLock<QuickSetup> = LazyLock::new(QuickSetup::made);

impl QuickSetup {
    pub fn offered() -> &'static Self {
        &OFFERED
    }

    fn made() -> Self {
        let written = |language: &str, key: &str| Lang::from(language).get(key).into_owned();
        Self {
            moderation: levels()
                .into_iter()
                .map(|level| {
                    let protection = Protection {
                        filters: level.filters,
                        raid: level.raid,
                    };
                    (level.id, protection)
                })
                .collect(),
            greeting: AVAILABLE
                .into_iter()
                .map(|language| (language, written(language, GREETING)))
                .collect(),
            untouched_greetings: AVAILABLE
                .into_iter()
                .map(|language| written(language, UNTOUCHED))
                .collect(),
        }
    }
}
