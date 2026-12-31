//! Whether a quick tournament still takes players.
use runique::{prelude::*, translation::Lang};

use super::bracket::settings_in;
use crate::sign_up_settings::is_over;
use entities_community_life::{custom_event_registration as registration, event};

/// The players of a team, its captain included; 1 for players alone.
pub fn team_size(event: &event::Model) -> i32 {
    settings_in(event.config.as_ref()).team_size
}

/// Why nobody signs up any more; `None` while it is open.
pub async fn why_closed<C: ConnectionTrait>(
    db: &C,
    event: &event::Model,
    lang: &Lang,
) -> Result<Option<String>, DbErr> {
    let said = |key: &str| Some(lang.get(key).into_owned());
    if is_over(event) {
        return Ok(said("bot.x6_tourn_reg_closed"));
    }
    let signed_up = || search!(registration::Entity => EventId eq event.id.as_str()).into_select();
    let is_drawn = signed_up()
        .filter(registration::Column::Seed.is_not_null())
        .count(db)
        .await?
        > 0;
    if is_drawn {
        return Ok(said("bot.x6_tourn_reg_started"));
    }
    let most = settings_in(event.config.as_ref()).max_entries;
    if most > 0 && signed_up().count(db).await? >= u64::from(most.unsigned_abs()) {
        let full = lang.get("bot.x6_tourn_full");
        return Ok(Some(full.replace("{max}", &most.to_string())));
    }
    Ok(None)
}
