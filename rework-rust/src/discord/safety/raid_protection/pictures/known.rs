//! A picture the server refuses for sure: its message goes and the catalogue learns from it.
// Bot: visionService.ts, `handleVision`, `reasonFor`, `logBlocked`.
use runique::{prelude::tracing, translation::Lang};

use super::punishment::{Refused, punish};
use discord_automod::message_filters::posted::Posted;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;
use guild_raid_protection::content::vision::{
    handling::matching::{How, Match},
    known_pictures::learning::learn_from,
};

pub(super) async fn refuse(posted: &Posted<'_>, settings: &Settings, found: &Match) {
    let (guild_id, user_id) = (posted.guild_id, posted.author.id());
    let (how, distance) = (found.how, found.likeness.distance);
    tracing::warn!(guild_id, user_id, ?how, distance, "image refusée supprimée");
    posted.remove().await;
    learn_from(&posted.engine.db, guild_id, found).await;

    let lang = posted.lang().await;
    let (registry, match_kind) = shown(found, lang);
    let named = |name: &str| said(lang, &format!("x9_vision_{name}"), &[]);
    let refused = Refused {
        picture: &found.picture,
        list: found.list.as_ref(),
        kind: "CATALOG",
        match_id: Some(found.entry_id()),
        similarity: Some(found.likeness.similarity()),
        reason: reason_of(found, lang),
        title: named("blocked_title"),
        details: [
            (named("field_registry"), registry),
            (named("field_match"), match_kind),
        ],
    };
    punish(posted, settings, refused, lang).await;
}

/// Where the picture was known from, and how close it is.
fn shown(found: &Match, lang: Lang) -> (String, String) {
    let registry = match &found.list {
        Some(list) => said(lang, "x9_vision_registry_list", &[("name", &list.name)]),
        None if found.is_of_server() => said(lang, "x9_vision_registry_server", &[]),
        None => said(lang, "x9_vision_registry_global", &[]),
    };
    let how = match found.how {
        How::SameFile => "x9_vision_match_exact",
        How::SamePicture => "x9_vision_match_variant",
        How::Inside => "x9_vision_match_window",
    };
    let how = said(lang, how, &[]);
    (registry, format!("{how} · {} %", found.percent()))
}

fn reason_of(found: &Match, lang: Lang) -> String {
    let place = match &found.list {
        Some(list) => said(lang, "x9_vision_where_list", &[("name", &list.name)]),
        None if found.is_of_server() => said(lang, "x9_vision_where_server", &[]),
        None => said(lang, "x9_vision_where_global", &[]),
    };
    let how = match found.how {
        How::SameFile => said(lang, "x9_vision_how_exact", &[]),
        How::SamePicture => {
            let percent = found.percent();
            said(lang, "x9_vision_how_variant", &[("percent", &percent)])
        }
        How::Inside => said(lang, "x9_vision_how_window", &[]),
    };
    let values = [("where", place.as_str()), ("how", how.as_str())];
    said(lang, "x9_vision_reason", &values)
}
