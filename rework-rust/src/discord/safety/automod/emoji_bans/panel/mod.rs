//! The panel that refuses the emojis and the stickers of a message: which ones, then a
//! sanction for each, one after the other.
// Bot: emojiBanPanel.ts, `handleEmojiBanSelect`.
mod sessions;
mod shown;

use runique::{prelude::*, translation::Lang};

use self::sessions::{Item, Session};
use base_database::data_server::data_server;
use base_discord::requests::messages::Message;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed, sending::calls::ComponentCall, turns::wait_for_turn,
};
use entities_protection::emoji_ban_rule::{Entity, Model as Ban};
use guild_automod::{
    emoji_bans::{MOST_RULES, put},
    formulaires::{
        NewEmojiBan,
        emoji_ban::{DISCORD_IMAGES, LONGEST_NAME, key_in},
    },
};

/// The identifier of what is being chosen follows.
pub const PREFIX: &str = "emojiban:";
const PICK_MENU: &str = "emojiban:pick:";
const SANCTION_MENU: &str = "emojiban:act:";

pub async fn on_choice(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.update_later().await?;
    let engine = &call.engine;
    let token = call.custom_id.rsplit(':').next().unwrap_or_default();
    // Two choices at once would each start from the same step.
    let _turn = wait_for_turn(format!("emoji-ban-panel:{token}")).await;

    let session = sessions::read(engine, token).await;
    let lang = session.as_ref().map_or(Lang::En, Session::lang);
    let Some(mut session) = session.filter(|session| session.guild_id == guild_id) else {
        return call.update(shown::refusal(lang, "expired")).await;
    };
    if session.invoker_id != call.user_id || !call.is_privileged {
        return call.update(shown::refusal(lang, "no_permission")).await;
    }

    let next = async {
        if call.custom_id.starts_with(PICK_MENU) {
            let places = call
                .values
                .iter()
                .filter_map(|value| value.parse::<usize>().ok());
            let places = places.filter(|place| *place < session.items.len());
            session.queue = places.collect();
            session.results.clear();
        } else if call.custom_id.starts_with(SANCTION_MENU) {
            let chosen = call.values.first().map_or("", String::as_str);
            sanction_next(engine, &mut session, &call.user_id, chosen).await?;
        }
        step(engine, &session, token).await
    };
    match next.await {
        Ok(Some(message)) => {
            sessions::write(engine, token, &session).await;
            call.update(message).await
        }
        Ok(None) => {
            sessions::end(engine, token).await;
            call.update(shown::summary(&session)).await
        }
        Err(failure) => {
            tracing::error!(%failure, guild_id, "panneau des emojis interdits en échec");
            call.update(shown::refusal(lang, "unexpected")).await
        }
    }
}

/// Gives its sanction to the element shown, or leaves it allowed.
async fn sanction_next(
    engine: &AEngine,
    session: &mut Session,
    user_id: &str,
    chosen: &str,
) -> Result<(), Failed> {
    if session.queue.is_empty() {
        return Ok(());
    }
    let place = session.queue.remove(0);
    let lang = session.lang();
    let Some(item) = session.items.get(place) else {
        return Ok(());
    };
    let display = item.display.as_str();
    let preset = shown::PRESETS.iter().find(|preset| preset.0 == chosen);
    let result = match preset {
        Some((_, action, duration_min, name)) => {
            let rule = rule_about(item, action, *duration_min);
            let refused = match rule {
                None => Some(shown::text(lang, "invalid_item", &[])),
                Some(rule) => {
                    let saved = put(engine, &session.guild_id, user_id, rule).await;
                    saved?.is_none().then(|| {
                        let most = MOST_RULES.to_string();
                        shown::text(lang, "max_rules", &[("max", &most)])
                    })
                }
            };
            match refused {
                Some(why) => format!("❌ {display} : {why}"),
                None => {
                    let label = shown::preset_label(lang, name);
                    let values = [("display", display), ("label", label.as_str())];
                    shown::text(lang, "result_banned", &values)
                }
            }
        }
        None => shown::text(lang, "result_skipped", &[("display", display)]),
    };
    session.results.push(result);
    Ok(())
}

fn rule_about(item: &Item, action: &str, duration_min: Option<i32>) -> Option<NewEmojiBan> {
    let icon = item.icon_url.clone();
    Some(NewEmojiBan {
        key: key_in(&item.kind, &item.key)?,
        kind: item.kind.clone(),
        name: Some(cut_text(&item.name, LONGEST_NAME).to_string()),
        icon_url: icon.filter(|icon| icon.starts_with(DISCORD_IMAGES)),
        action: action.to_string(),
        duration_min,
    })
}

/// The next element to sanction; `None` once there is none left.
async fn step(engine: &AEngine, session: &Session, token: &str) -> Result<Option<Message>, Failed> {
    let Some(place) = session.queue.first().copied() else {
        return Ok(None);
    };
    let known = match session.items.get(place) {
        Some(item) => rule_of(engine, &session.guild_id, item).await?,
        None => None,
    };
    Ok(shown::sanction_step(session, token, place, known.as_ref()))
}

async fn rule_of(engine: &AEngine, guild_id: &str, item: &Item) -> Result<Option<Ban>, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let (kind, key) = (item.kind.as_str(), item.key.as_str());
    search!(Entity => GuildId eq data_id, Kind eq kind, Key eq key)
        .first(db)
        .await
}
