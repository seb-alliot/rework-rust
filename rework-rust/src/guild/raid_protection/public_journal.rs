//! The public journal of the sanctions, when the server shows one. The bot posts each
//! sanction there as it is given; the one confirmed later is posted here.
// Bot: modTransparencyService.ts, `publishModlogEntry`; modTransparencyPolicy.ts.
use runique::{prelude::*, regex::Regex, translation::Lang};

use base_database::{data_server::data_server, db::now};
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::channels,
};
use base_web::response::Failure;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_protection::mod_transparency_config::Entity;
use entities_sanctions::sanction::Model;
use guild_moderation::bot_texts::said;

const RED: u32 = 0xed_42_45;
const LONGEST_REASON: usize = 200;
/// What the filters of the journal call a silence, and what a moderator gives.
const SILENCE: &str = "TIMEOUT";
const BY_HAND: &str = "MANUAL";

/// Links, which are evidence, and mentions stay out of what everyone reads.
static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)https?://\S+|<[@#][!&]?[0-9]+>|@(?:everyone|here)")
        .expect("the pattern is written here")
});

/// Posts a silence a moderator gave on `guild_id`, if the server shows those.
pub(crate) async fn publish_silence(
    db: &ADb,
    guild_id: &str,
    given: &Model,
    lang: Lang,
) -> Result<(), Failure> {
    let data_id = data_server(db, guild_id).await;
    let settings = search!(Entity => GuildId eq data_id, ModlogEnabled eq true)
        .first(db)
        .await?;
    let Some(settings) = settings else {
        return Ok(());
    };
    // An empty list lets everything through.
    let lets = |listed: Option<&Vec<String>>, name: &str| {
        listed.is_none_or(|listed| listed.is_empty() || listed.iter().any(|one| one == name))
    };
    let channel_id = settings.modlog_channel_id.as_deref();
    let Some(channel_id) = channel_id.filter(|_| {
        lets(settings.modlog_types.as_ref(), SILENCE)
            && lets(settings.modlog_sources.as_ref(), BY_HAND)
    }) else {
        return Ok(());
    };
    let Some(channel) = channels::to_write_in(guild_id, channel_id).await? else {
        return Ok(());
    };

    let text = |key: &str| said(lang, &format!("mtr_{key}"), &[]);
    let tag = given.target_tag.as_deref().filter(|tag| !tag.is_empty());
    let tag = tag.map(|tag| format!(" · {tag}")).unwrap_or_default();
    let target = format!("<@{}>{tag}", given.target_user_id);
    let mut fields = vec![
        (text("modlog_member"), target, true),
        (text("modlog_source"), text("src_MANUAL"), true),
    ];
    if let Some(seconds) = given.duration_seconds.filter(|seconds| *seconds > 0) {
        fields.push((text("modlog_duration"), lasting(seconds, lang), true));
    }
    if settings.modlog_show_moderator {
        let moderator = format!("<@{}>", given.moderator_user_id);
        fields.push((text("modlog_moderator"), moderator, true));
    }
    let reason = public_reason(&given.reason);
    if let Some(reason) = reason.filter(|_| settings.modlog_show_reason) {
        fields.push((text("modlog_reason"), reason, false));
    }
    let embed = Embed {
        title: text("type_TIMEOUT"),
        color: RED,
        fields,
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    post(&channel.id, &Message::embed(embed)).await?;
    Ok(())
}

fn public_reason(reason: &str) -> Option<String> {
    let shown = HIDDEN.replace_all(reason, "");
    let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    if shown.is_empty() {
        return None;
    }
    Some(if length(&shown) > LONGEST_REASON {
        format!("{}…", cut_text(&shown, LONGEST_REASON - 1))
    } else {
        shown
    })
}

/// `1 j 2 h 5 min`.
fn lasting(seconds: i32, lang: Lang) -> String {
    let day = if lang.code() == "fr" { "j" } else { "d" };
    let parts = [
        (seconds / 86_400, day),
        (seconds % 86_400 / 3600, "h"),
        (seconds % 3600 / 60, "min"),
    ];
    let parts = parts.iter().filter(|(count, _)| *count > 0);
    let parts: Vec<_> = parts
        .map(|(count, unit)| format!("{count} {unit}"))
        .collect();
    if parts.is_empty() {
        format!("{seconds} s")
    } else {
        parts.join(" ")
    }
}
