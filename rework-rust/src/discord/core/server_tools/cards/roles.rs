//! The card of a role (`apps/bot/src/services/moderation/roleInfoCard.ts`).
use runique::{prelude::*, translation::Lang};
use twilight_model::guild::Permissions;

use base_discord::{
    requests::messages::Embed,
    rights::reach::{by_height, top_role},
    server_content::server::{self, Role, Server},
};
use base_discord_people::identities::IMAGES;
use base_redis::role_sizes;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds::asked_by, lists::joined_within, panels::PRIMARY},
    sending::calls::Call,
};
use guild_raid_protection::role_hierarchy::{Reason, reasons_against};

use super::{
    Field, LONGEST_FIELD, and_more, dangerous, day_of,
    kotbo_settings::{Kind, settings_field},
};

/// `None` when the server doesn't have the role any more. Who gives the roles also sees the
/// settings of Kotbo that use it, and what to look out for.
pub async fn of_role(call: &Call, guild_id: &str, role_id: &str) -> Result<Option<Embed>, Failed> {
    let mut found = server::server(guild_id).await?;
    if !has_role(&found, role_id) {
        found = server::read_again(guild_id).await?;
    }
    let server = (*found).as_ref();
    let Some((server, role)) = server.and_then(|server| Some((server, server.role(role_id)?)))
    else {
        return Ok(None);
    };
    let bot_id = server::bot_id().await?;
    let bot = server::member(guild_id, &bot_id).await?;
    let bot_top = (*bot).as_ref().and_then(|bot| top_role(server, bot));
    let reasons = bot_top.map_or_else(Vec::new, |top| reasons_against(role, top));

    let lang = call.lang;
    let mut fields = vec![
        (
            said(lang, "fi_role_dangerous_title"),
            dangerous::dangerous_among(lang, role.permissions())
                .unwrap_or_else(|| said(lang, "fi_none")),
            false,
        ),
        given_by_channels(lang, server, role),
    ];
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    if permissions
        .is_some_and(|may| may.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_ROLES))
    {
        fields.push(settings_field(&call.engine.db, lang, guild_id, Kind::Role, role_id).await);
        fields.push(alerts(lang, role, &reasons, bot_top));
    }
    let icon = role.icon.as_ref();
    Ok(Some(Embed {
        title: format!("@{}", role.name),
        description: Some(summary(call, server, role, &reasons).await),
        color: match role.color {
            0 => PRIMARY,
            color => color,
        },
        fields,
        footer: Some(asked_by(call)),
        thumbnail: icon.map(|hash| format!("{IMAGES}/role-icons/{role_id}/{hash}.webp?size=128")),
        ..Embed::default()
    }))
}

fn has_role(server: &Option<Server>, role_id: &str) -> bool {
    let server = server.as_ref();
    server.is_some_and(|server| server.role(role_id).is_some())
}

async fn summary(call: &Call, server: &Server, role: &Role, reasons: &[Reason]) -> String {
    let lang = call.lang;
    let yes_or_no = |is_so: bool| said(lang, if is_so { "fi_yes" } else { "fi_no" });
    let below = server
        .roles
        .iter()
        .filter(|other| by_height(other, role).is_lt());
    let values = [
        ("id", role.id.as_str()),
        ("color", &format!("#{:06x}", role.color)),
        ("position", &below.count().to_string()),
        ("total", &(server.roles.len() - 1).to_string()),
    ];
    let mut lines = vec![said_with(lang, "fi_role_summary", &values)];
    if let Some(count) = size_of(call, server, role).await {
        let count = [("count", &*count.to_string())];
        lines.push(said_with(lang, "fi_role_members", &count));
    }
    let made = [("date", &*day_of(&role.id))];
    lines.push(said_with(lang, "fi_role_created", &made));
    let flags = [
        ("hoist", &*yes_or_no(role.hoist)),
        ("mentionable", &yes_or_no(role.mentionable)),
    ];
    lines.push(said_with(lang, "fi_role_flags", &flags));
    let held_by = reasons.iter().find_map(|reason| match reason {
        Reason::AboveBot | Reason::BotTopRole => None,
        Reason::BotManaged => Some("fi_reason_bot_managed"),
        Reason::Booster => Some("fi_reason_booster"),
        Reason::Integration => Some("fi_reason_integration"),
    });
    if let Some(reason) = held_by {
        let reason = [("reason", &*said(lang, reason))];
        lines.push(said_with(lang, "fi_role_managed", &reason));
    }
    lines.join("\n")
}

/// How many members have it, `None` when Discord doesn't tell.
async fn size_of(call: &Call, server: &Server, role: &Role) -> Option<i64> {
    if server.is_everyone(role) {
        return server.member_count;
    }
    match role_sizes::of_server(&call.engine, server.id()).await {
        Ok(sizes) => Some(sizes.get(&role.id).copied().unwrap_or(0)),
        Err(error) => {
            tracing::debug!(%error, "nombre de membres d'un rôle inconnu");
            None
        }
    }
}

/// A channel may give what the role itself doesn't.
fn given_by_channels(lang: Lang, server: &Server, role: &Role) -> Field {
    let given = server.channels.iter().filter_map(|channel| {
        let (allowed, _) = channel.rule_of(&role.id);
        let dangerous = dangerous::dangerous_among(lang, allowed)?;
        Some(format!("<#{}> : {dangerous}", channel.id))
    });
    let given = Vec::from_iter(given);
    let value = if given.is_empty() {
        said(lang, "fi_role_channels_none")
    } else {
        joined_within(&given, "\n", LONGEST_FIELD, |count| and_more(lang, count))
    };
    (said(lang, "fi_role_channels_title"), value, false)
}

fn alerts(lang: Lang, role: &Role, reasons: &[Reason], bot_top: Option<&Role>) -> Field {
    let mut alerts = Vec::new();
    if reasons.contains(&Reason::AboveBot) {
        let bot_role = bot_top.map(|top| format!("<@&{}>", top.id));
        let bot_role = [("botRole", &*bot_role.unwrap_or_default())];
        alerts.push(said_with(lang, "fi_alert_above_bot", &bot_role));
    }
    if reasons.contains(&Reason::BotTopRole) {
        alerts.push(said(lang, "fi_alert_bot_top"));
    }
    if role.mentionable {
        let text = if dangerous::is_critical(role.permissions()) {
            "fi_alert_mentionable_dangerous"
        } else {
            "fi_alert_mentionable"
        };
        alerts.push(said(lang, text));
    }
    let value = if alerts.is_empty() {
        said(lang, "fi_alerts_none")
    } else {
        let alerts = alerts.iter().map(|alert| format!("⚠️ {alert}"));
        Vec::from_iter(alerts).join("\n")
    };
    (said(lang, "fi_alerts_title"), value, false)
}
