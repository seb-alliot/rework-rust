//! The card of a channel (`apps/bot/src/services/moderation/channelInfoCard.ts`).
use std::cmp::Reverse;

use runique::{prelude::*, translation::Lang};

use base_discord::{
    requests::messages::Embed,
    rights::permissions::VIEW_CHANNEL,
    server_content::server::{self, Channel, Server},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        embeds::asked_by,
        lists::joined_within,
        panels::{PRIMARY, WARNING},
    },
    sending::calls::Call,
};

use super::{
    Field, LONGEST_FIELD, and_more, dangerous, day_of,
    kotbo_settings::{Kind, settings_field},
};

/// Left in its field to what comes before and after the roles.
const ROOM_AROUND_ROLES: usize = 120;
/// Discord gives a thousand members at a time: beyond, those who see the channel aren't
/// counted.
const MOST_MEMBERS: i64 = 25_000;

/// `None` when the server doesn't have the channel any more, and for a thread, which
/// follows its channel.
pub async fn of_channel(
    call: &Call,
    guild_id: &str,
    channel_id: &str,
) -> Result<Option<Embed>, Failed> {
    let found = server::server(guild_id).await?;
    let server = (*found).as_ref();
    let shown = server.and_then(|server| Some((server, server.channel(channel_id)?)));
    let Some((server, channel)) = shown.filter(|(_, channel)| !channel.is_thread()) else {
        return Ok(None);
    };
    let lang = call.lang;
    let db = &call.engine.db;
    let mut fields = vec![
        viewers(lang, server, channel).await,
        own_rules(lang, server, channel),
        settings_field(db, lang, guild_id, Kind::Channel, channel_id).await,
    ];
    let everyone = server.role(server.id());
    let of_everyone = everyone.map_or(0, |everyone| server.given_by_role(channel, everyone));
    let dangerous = dangerous::dangerous_among(lang, of_everyone);
    let is_alarming = dangerous.is_some();
    if let Some(permissions) = dangerous {
        let alert = [("perms", permissions.as_str())];
        let alert = said_with(lang, "fi_channel_alert_everyone", &alert);
        fields.push((said(lang, "fi_alerts_title"), format!("⚠️ {alert}"), false));
    }
    Ok(Some(Embed {
        title: format!("#{}", channel.name),
        description: Some(summary(lang, server, channel)),
        color: if is_alarming { WARNING } else { PRIMARY },
        fields,
        footer: Some(asked_by(call)),
        ..Embed::default()
    }))
}

fn summary(lang: Lang, server: &Server, channel: &Channel) -> String {
    let category = channel.parent_id().map(|id| format!("<#{id}>"));
    let has_category = category.is_some();
    let category = category.unwrap_or_else(|| said(lang, "fi_channel_no_category"));
    let values = [("id", channel.id.as_str()), ("category", &category)];
    let made = [("date", &*day_of(&channel.id))];
    let mut lines = vec![
        said_with(lang, "fi_channel_summary", &values),
        said_with(lang, "fi_role_created", &made),
    ];
    if has_category {
        let is_synced = server.follows_category(channel);
        let is_synced = said(lang, if is_synced { "fi_yes" } else { "fi_no" });
        lines.push(said_with(
            lang,
            "fi_channel_synced",
            &[("synced", &is_synced)],
        ));
    }
    lines.join("\n")
}

/// Everybody, or the roles that see it, then how many members do.
async fn viewers(lang: Lang, server: &Server, channel: &Channel) -> Field {
    let mut value = if server.is_open(channel) {
        said(lang, "fi_channel_viewers_everyone")
    } else {
        let mut roles: Vec<_> = server
            .roles
            .iter()
            .filter(|role| {
                !server.is_everyone(role) && server.given_by_role(channel, role) & VIEW_CHANNEL != 0
            })
            .collect();
        roles.sort_by_key(|role| Reverse(role.position));
        let roles = roles.iter().map(|role| format!("<@&{}>", role.id));
        let roles = Vec::from_iter(roles);
        if roles.is_empty() {
            said(lang, "fi_channel_viewers_none")
        } else {
            let room = LONGEST_FIELD - ROOM_AROUND_ROLES;
            let roles = joined_within(&roles, ", ", room, |count| and_more(lang, count));
            said_with(lang, "fi_channel_viewers_roles", &[("roles", &roles)])
        }
    };
    if server
        .member_count
        .is_some_and(|count| count <= MOST_MEMBERS)
    {
        match server::all_members(server.id()).await {
            Ok(members) => {
                let members = members.iter();
                let count = members.filter(|member| server.shows(&channel.id, member));
                let count = [("count", &*count.count().to_string())];
                value.push('\n');
                value.push_str(&said_with(lang, "fi_channel_viewers_count", &count));
            }
            Err(error) => tracing::debug!(%error, "lecteurs d'un salon non comptés"),
        }
    }
    (said(lang, "fi_channel_viewers_title"), value, false)
}

/// What the channel itself allows and denies: the highest roles first, then the members.
fn own_rules(lang: Lang, server: &Server, channel: &Channel) -> Field {
    let mut rules: Vec<_> = channel
        .rules()
        .map(|(id, allowed, denied)| (server.role(id), id, allowed, denied))
        .collect();
    rules.sort_by_key(|(role, ..)| Reverse(role.map(|role| role.position)));
    let rules = rules.into_iter().map(|(role, id, allowed, denied)| {
        let target = match role {
            Some(role) if server.is_everyone(role) => "@everyone".to_string(),
            Some(_) => format!("<@&{id}>"),
            None => format!("<@{id}>"),
        };
        let parts = [("✅", allowed), ("⛔", denied)];
        let parts = parts
            .into_iter()
            .filter(|(_, permissions)| *permissions != 0);
        let parts = parts
            .map(|(mark, permissions)| format!("{mark} {}", dangerous::listed(lang, permissions)));
        let parts = Vec::from_iter(parts).join(" · ");
        let parts = if parts.is_empty() { "-" } else { &parts };
        format!("{target} : {parts}")
    });
    let rules = Vec::from_iter(rules);
    let value = if rules.is_empty() {
        said(lang, "fi_channel_overrides_none")
    } else {
        joined_within(&rules, "\n", LONGEST_FIELD, |count| and_more(lang, count))
    };
    (said(lang, "fi_channel_overrides_title"), value, false)
}
