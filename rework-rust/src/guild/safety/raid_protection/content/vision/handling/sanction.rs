//! What a refused picture costs its author.
// Bot: visionService.ts, `sanctionFor`, `decideVisionReview`.
use runique::{aliases::ADb, chrono::TimeDelta, prelude::*, translation::Lang};

use crate::settings;
use base_database::{data_server::data_server_of, db::now};
use base_discord::{
    requests::messages::remove,
    server_content::{
        channels,
        server::{self, User},
    },
};
use base_web::response::Failure;
use entities_protection::{
    raid_protection_config::Model as Settings,
    vision_list::{self as list, Model as List},
    vision_review as review,
};
use entities_sanctions::sanction;
use guild_moderation::{
    applied_sanctions::{
        Person, Source,
        by_filter::{Chosen, give, label},
    },
    bot_texts::said,
};

const KNOWN: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];
const USUAL: &str = "TIMEOUT";
/// Several images of a member judged in a row cost one sanction.
const BETWEEN_SANCTIONS: TimeDelta = TimeDelta::minutes(1);

/// The action and its minutes: those of the list, else the usual ones of the server.
pub fn chosen<'a>(settings: &'a Settings, list: Option<&'a List>) -> (&'a str, Option<i32>) {
    let of_list = list.and_then(|list| Some((list.sanction.as_deref()?, list.duration_min)));
    let of_list = of_list.filter(|(action, _)| !action.is_empty());
    let of_server = (
        settings.vision_sanction.as_str(),
        settings.vision_duration_min,
    );
    let (action, duration_min) = of_list.unwrap_or(of_server);
    let action = Some(action).filter(|action| KNOWN.contains(action));
    let duration_min = duration_min.filter(|minutes| *minutes > 0);
    (action.unwrap_or(USUAL), duration_min)
}

/// Removes the message left waiting and sanctions its author; tells what they got.
pub(in crate::content::vision) async fn punish(
    db: ADb,
    guild_id: String,
    judged: review::Model,
    lang: Lang,
) -> Option<String> {
    let given = try_punish(&db, &guild_id, &judged, lang).await;
    given.unwrap_or_else(|why| {
        let user_id = &judged.author_id;
        tracing::warn!(
            ?why,
            guild_id,
            user_id,
            "auteur d'une image refusée non sanctionné"
        );
        None
    })
}

async fn try_punish(
    db: &ADb,
    guild_id: &str,
    judged: &review::Model,
    lang: Lang,
) -> Result<Option<String>, Failure> {
    let channel_id = judged.channel_id.as_str();
    if let Some(message_id) = judged.message_id.as_deref()
        && channels::is_of_server(channel_id, guild_id).await?
        && let Err(error) = remove(channel_id, message_id, "").await
    {
        tracing::warn!(%error, message_id, "message d'une image refusée non supprimé");
    }
    let settings = settings::of_server(db, guild_id).await?;
    let list = match judged.list_id.as_deref() {
        Some(id) => {
            search!(list::Entity => Id eq id, GuildId eq judged.guild_id.as_str())
                .first(db)
                .await?
        }
        None => None,
    };
    let (action, duration_min) = chosen(&settings, list.as_ref());
    if action == "DELETE" {
        return Ok(Some(label("DELETE", duration_min)));
    }

    let author_id = judged.author_id.as_str();
    if was_just_sanctioned(db, guild_id, judged).await? {
        return Ok(None);
    }
    let (account, author) = tokio::try_join!(
        server::ask_user(author_id),
        server::ask_member(guild_id, author_id),
    )?;
    let Some(account) = account else {
        return Ok(None);
    };
    let reason = match &list {
        Some(list) => said(lang, "x9_vision_reason_staff_list", &[("name", &list.name)]),
        None => said(lang, "x9_vision_reason_staff_scam", &[]),
    };
    let target = Person::new(author_id, User::tag(&account));
    let chosen = Chosen {
        action,
        duration_min,
        source: Source::Vision,
    };
    let given = give(db, guild_id, (&target, author.as_ref()), chosen, &reason).await?;
    Ok(given.map(|action| label(action, duration_min)))
}

/// Whether the bot sanctioned the author a moment ago.
async fn was_just_sanctioned(
    db: &ADb,
    guild_id: &str,
    judged: &review::Model,
) -> Result<bool, Failure> {
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let bot_id = server::bot_id().await?;
    let since = now() - BETWEEN_SANCTIONS;
    let given = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId eq judged.author_id.as_str(),
        ModeratorUserId eq bot_id, CreatedAt gte since)
    .count(db)
    .await?;
    Ok(given > 0)
}
