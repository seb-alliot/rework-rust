//! What completes the options of `/giveaway start`: the template by its name, and the item
//! by an identifier nobody knows by heart.
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{CommandCall, Suggestion},
};
use guild_giveaways::{prize_items, templates_by_name};

/// What Discord takes.
const LONGEST_NAME: usize = 100;

pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return call.suggest(&[]).await;
    };
    let db = &call.engine.db;
    let (option, typed) = call.typed().unwrap_or_default();
    let typed = typed.to_lowercase();
    let is_so = |name: &str| name.to_lowercase().contains(&typed);
    let suggestions: Vec<Suggestion> = if option == "item" {
        let items = prize_items::given_by(db, guild_id).await?.into_iter();
        items
            .filter(|(_, name, _)| is_so(name))
            .map(|(id, name, emoji)| Suggestion {
                name: shown(format!("{emoji} {name}").trim_start()),
                value: id,
            })
            .collect()
    } else {
        let templates = templates_by_name::names(db, guild_id).await?.into_iter();
        templates
            .filter(|(name, _)| is_so(name))
            .map(|(name, prize)| Suggestion {
                name: shown(&format!("{name} — {prize}")),
                value: name,
            })
            .collect()
    };
    call.suggest(&suggestions).await
}

fn shown(name: &str) -> String {
    cut_text(name, LONGEST_NAME).to_string()
}
