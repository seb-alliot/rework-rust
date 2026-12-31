//! `/shield` and the buttons of its panel: the alert level of the server.
// Bot: commands/admin/shield.ts; interactionHandler.ts, `shield:set:`.
use runique::translation::with_lang;

use crate::{settings, told};
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    screens::embeds,
    sending::calls::{Call, CommandCall, ComponentCall},
};
use entities_protection::raid_protection_config::Model;
use guild_moderation::bot_texts::said;
use guild_raid_protection::shield::{Changed, Level, change_level, post_panel};

/// The level follows.
pub const SET: &str = "shield:set:";

const LONGEST_FIELD: usize = 1024;

pub async fn shield(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let embed = match call.path().as_slice() {
        ["set"] => set(call, guild_id).await?,
        ["panel"] => publish(call, guild_id).await?,
        _ => {
            let settings = settings::read(&call.engine.db, guild_id).await?;
            Some(status(call, settings.as_ref()))
        }
    };
    let Some(embed) = embed else {
        return Ok(());
    };
    call.edit_answer(&Message::embed(embed)).await
}

fn title_of(call: &Call, level: Level) -> String {
    let (number, name) = (level.number().to_string(), level.name(call.lang));
    let values = [("level", number.as_str()), ("name", name.as_str())];
    let title = said(call.lang, "x1_shield_title", &values);
    format!("{} {title}", level.emoji())
}

/// One warning a line.
fn listed(warnings: &[String]) -> String {
    let lines: Vec<String> = warnings.iter().map(|line| format!("• {line}")).collect();
    lines.join("\n")
}

/// The level brought to `level`, or why it can't be now.
async fn change(
    call: &Call,
    guild_id: &str,
    level: Level,
) -> Result<Result<Changed, String>, Failed> {
    let work = change_level(&call.engine, guild_id, level, &call.user_id);
    match with_lang(call.lang, work).await {
        Ok(changed) => Ok(Ok(changed)),
        Err(failure) => told(failure).map(Err),
    }
}

async fn set(call: &CommandCall, guild_id: &str) -> Result<Option<Embed>, Failed> {
    let lang = call.lang;
    let asked = call.integer("level");
    let level = asked.and_then(|level| Level::numbered(i32::try_from(level).ok()?));
    let Some(level) = level else {
        return Ok(None);
    };
    let changed = match change(call, guild_id, level).await? {
        Ok(changed) => changed,
        Err(why) => return Ok(Some(embeds::failure(lang, &why, String::new()).await)),
    };
    let mut embed = embeds::success(lang, &title_of(call, level), level.summary(lang)).await;
    if !changed.warnings.is_empty() {
        let warnings = listed(&changed.warnings);
        let warnings = cut_text(&warnings, LONGEST_FIELD).to_string();
        let title = said(lang, "x1_shield_partial", &[]);
        embed.fields.push((title, warnings, false));
    }
    Ok(Some(embed))
}

async fn publish(call: &CommandCall, guild_id: &str) -> Result<Option<Embed>, Failed> {
    let lang = call.lang;
    let Some(channel) = call.channel("channel") else {
        return Ok(None);
    };
    let channel_id = channel.id.to_string();
    Ok(Some(
        match post_panel(&call.engine, guild_id, &channel_id).await {
            Ok(_) => {
                let title = said(lang, "x1_shield_panel_ok_title", &[]);
                let body = said(lang, "x1_shield_panel_ok_body", &[("id", &channel_id)]);
                embeds::success(lang, &title, body).await
            }
            Err(failure) => {
                let title = said(lang, "x1_shield_panel_fail_title", &[]);
                embeds::failure(lang, &title, told(failure)?).await
            }
        },
    ))
}

fn status(call: &CommandCall, settings: Option<&Model>) -> Embed {
    let lang = call.lang;
    let level = settings.map(Level::of).unwrap_or_default();
    let since = settings.and_then(|settings| {
        let changed_at = settings.shield_changed_at?.and_utc().timestamp();
        let by = settings.shield_changed_by.as_deref();
        let by = by.filter(|id| !id.is_empty());
        let by = by.map(|id| said(lang, "x1_shield_by", &[("id", id)]));
        Some(format!("<t:{changed_at}:R>{}", by.unwrap_or_default()))
    });
    let panel = settings.and_then(|settings| settings.shield_panel_channel_id.as_deref());
    let panel = panel.filter(|id| !id.is_empty());
    let or_said = |known: Option<String>, key: &str| known.unwrap_or_else(|| said(lang, key, &[]));
    Embed {
        title: title_of(call, level),
        color: level.color(),
        description: Some(level.summary(lang)),
        fields: vec![
            (
                said(lang, "x1_shield_since", &[]),
                or_said(since, "x1_shield_always"),
                true,
            ),
            (
                said(lang, "x1_shield_panel", &[]),
                or_said(panel.map(|id| format!("<#{id}>")), "x1_shield_panel_none"),
                true,
            ),
        ],
        ..Embed::default()
    }
}

/// Who sees the channel of the panel may change the level: it is kept for the team.
pub async fn set_from_panel(call: &ComponentCall) -> Result<(), Failed> {
    let lang = call.lang;
    let level = call.custom_id.strip_prefix(SET);
    let level = level.and_then(|level| Level::numbered(level.parse().ok()?));
    let (Some(guild_id), Some(level)) = (call.guild_id.as_deref(), level) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let answer = match change(call, guild_id, level).await? {
        Ok(changed) => {
            let mut lines = vec![format!(
                "{} **Shield {} : {}**. {}",
                level.emoji(),
                level.number(),
                level.name(lang),
                level.summary(lang),
            )];
            if !changed.warnings.is_empty() {
                lines.push(String::new());
                lines.push(said(lang, "x2_ih_shield_partial", &[]));
                lines.push(listed(&changed.warnings));
            }
            lines.join("\n")
        }
        Err(why) => format!("❌ {why}"),
    };
    call.edit_answer(&Message::text(answer)).await
}
