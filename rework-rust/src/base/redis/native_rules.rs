//! Asking the Rust bot to copy the filters of a server to Discord's own AutoMod, once it
//! has the module. The TypeScript bot does it by itself when it is told of the change.
use runique::prelude::{AEngine, Duration, serde_json::Value, tokio, tracing};

use crate::asked_of_bot::{Unanswered, ask};

/// As in the registry of the modules.
const AUTOMOD: &str = "automod";

/// All the rules, that of the nicknames included.
pub const COPY_FILTERS: &str = "native_rules_copy";
/// That of the nicknames alone.
pub const COPY_NICKNAMES: &str = "native_nickname_rule_copy";

/// Seven rules, at Discord's pace.
const LONGEST_COPY: Duration = Duration::from_secs(45);

/// Nobody waits for it.
pub fn copy_filters(engine: &AEngine, guild_id: &str) {
    ask_for(engine, guild_id, COPY_FILTERS);
}

/// The same, when only the nicknames or the refused words changed.
pub fn copy_nicknames(engine: &AEngine, guild_id: &str) {
    ask_for(engine, guild_id, COPY_NICKNAMES);
}

fn ask_for(engine: &AEngine, guild_id: &str, name: &'static str) {
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        let asked = ask(&engine, AUTOMOD, name, &guild_id, Value::Null, LONGEST_COPY);
        match asked.await {
            // Slow, the bot still does it.
            Ok(_) | Err(Unanswered::NotTakenOver | Unanswered::TooSlow) => {}
            Err(error) => tracing::warn!(?error, guild_id, name, "AutoMod de Discord non recopié"),
        }
    });
}
