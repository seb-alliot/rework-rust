//! The list of the other channels of a bridge, at the end of the description of each.
use std::time::Duration;

use runique::{prelude::*, translation::Lang};

use super::{bridge::Bridge, linked, server_invitations};
use base_discord::{
    DiscordError,
    server_content::{
        channel_changes::{self, ChannelSettings},
        channels, server,
        server::kind,
    },
};
use base_writing::sent_values::{cut_text, length};
use guild_core::language::spoken_on;

const START: &str = "🔗 ──── Kotbo Link ────";
const END: &str = "──── Kotbo Link 🔗";
/// The invitation alone, as older bridges wrote it.
const LONE_INVITATION: &str = "🔗 https://discord.gg/";
const LONGEST_TOPIC: usize = 1024;
/// The two marks, the title and the signature: what a list too long keeps.
const KEPT_LINES: usize = 4;
/// Discord lets a description change twice in this time.
const BETWEEN_TRIES: Duration = Duration::from_secs(10 * 60);

/// Whether the servers of a list come with an invitation to join them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Invitations {
    Shown,
    Hidden,
}

/// `topic` without what the bridges wrote in it.
fn without_list(topic: &str) -> String {
    let mut left = String::with_capacity(topic.len());
    let mut rest = topic;
    while let Some(start) = rest.find(START) {
        let after = &rest[start + START.len()..];
        let Some(end) = after.find(END) else { break };
        let before = &rest[..start];
        left.push_str(before.strip_suffix('\n').unwrap_or(before));
        let after = &after[end + END.len()..];
        rest = after.strip_prefix('\n').unwrap_or(after);
    }
    left.push_str(rest);

    let mut cleaned = String::with_capacity(left.len());
    let mut rest = left.as_str();
    while let Some(start) = rest.find(LONE_INVITATION) {
        let before = &rest[..start];
        cleaned.push_str(before.strip_suffix('\n').unwrap_or(before));
        let after = &rest[start + LONE_INVITATION.len()..];
        rest = &after[after.find(char::is_whitespace).unwrap_or(after.len())..];
    }
    cleaned.push_str(rest);
    cleaned.trim().to_string()
}

/// Writes in the channel the description that `described` makes of the one it has.
async fn describe(
    guild_id: &str,
    channel_id: &str,
    described: impl Fn(&str) -> String,
) -> Result<(), DiscordError> {
    let Some(channel) = channels::read(channel_id).await? else {
        return Ok(());
    };
    let has_topic = matches!(
        channel.kind,
        kind::TEXT | kind::ANNOUNCEMENT | kind::FORUM | kind::MEDIA
    );
    if !has_topic || channel.guild_id.as_deref() != Some(guild_id) {
        return Ok(());
    }
    let current = channel.topic.as_deref().unwrap_or_default();
    let topic = described(current);
    if topic == current {
        return Ok(());
    }
    let settings = ChannelSettings {
        topic: Some(topic),
        ..Default::default()
    };
    channel_changes::edit(channel_id, &settings, "").await
}

/// The other channels, those of another server by its name and an invitation.
async fn lines_for(
    bridge: &Bridge,
    member: &linked::Model,
    lang: Lang,
    invitations: &HashMap<&str, Option<String>>,
) -> Vec<String> {
    let others = bridge.members.iter().filter(|other| other.id != member.id);
    let count = others.clone().count().to_string();
    let title = match &bridge.group.name {
        Some(name) if !name.is_empty() => lang
            .get("bot.y6_clink_topic_named")
            .replace("{count}", &count)
            .replace("{name}", name),
        _ => lang
            .get("bot.y6_clink_topic_plain")
            .replace("{count}", &count),
    };
    let mut lines = vec![START.to_string(), title];
    for other in others {
        if other.guild_id == member.guild_id {
            lines.push(format!("• <#{}>", other.channel_id));
            continue;
        }
        let server = server::server(&other.guild_id).await.ok();
        let server = server.as_deref().and_then(Option::as_ref);
        let name = server.map_or(other.guild_id.as_str(), |server| server.name.as_str());
        lines.push(
            match invitations.get(other.id.as_str()).and_then(Option::as_ref) {
                Some(url) => format!("• {name} - {url}"),
                None => format!("• {name}"),
            },
        );
    }
    let author = format!("<@{}>", bridge.group.created_by_user_id);
    lines.push(lang.get("bot.y6_clink_topic_by").replace("{user}", &author));
    lines.push(END.to_string());
    lines
}

/// The list, without its last channels when a description has no room for them.
fn list_in(mut lines: Vec<String>) -> String {
    let mut list = lines.join("\n");
    while length(&list) > LONGEST_TOPIC && lines.len() > KEPT_LINES {
        lines.remove(lines.len() - 3);
        list = lines.join("\n");
    }
    list
}

/// Writes the list in every channel of the bridge; gives back those Discord refused
/// to change for now.
async fn write_lists(
    db: &ADb,
    bridge: &Bridge,
    only: Option<&HashSet<String>>,
    shown: Invitations,
) -> HashSet<String> {
    let mut invitations: HashMap<&str, Option<String>> = HashMap::new();
    let mut late = HashSet::new();
    for member in &bridge.members {
        if only.is_some_and(|only| !only.contains(&member.id)) {
            continue;
        }
        let lang = spoken_on(db, &member.guild_id).await;
        for other in &bridge.members {
            if shown == Invitations::Hidden
                || other.guild_id == member.guild_id
                || invitations.contains_key(other.id.as_str())
            {
                continue;
            }
            let url = server_invitations::lasting(db, other, &member.guild_id, lang).await;
            let url = url.unwrap_or_else(|error| {
                let channel_id = &other.channel_id;
                tracing::warn!(%error, %channel_id, "invitation d'un salon relié impossible");
                None
            });
            invitations.insert(&other.id, url);
        }
        let list = list_in(lines_for(bridge, member, lang, &invitations).await);
        let written = describe(&member.guild_id, &member.channel_id, |topic| {
            let own = without_list(topic);
            let topic = if own.is_empty() {
                list.clone()
            } else {
                format!("{own}\n{list}")
            };
            cut_text(&topic, LONGEST_TOPIC).to_string()
        });
        if let Err(error) = written.await {
            let channel_id = &member.channel_id;
            tracing::warn!(%error, %channel_id, "description d'un salon relié non écrite");
            if matches!(error, DiscordError::Unavailable(_)) {
                late.insert(member.id.clone());
            }
        }
    }
    late
}

/// Writes the lists of the bridge `id` again, aside: Discord may have us wait for
/// several minutes before a description changes.
pub(super) fn refresh(engine: &AEngine, id: &str, shown: Invitations) {
    let engine = engine.clone();
    let id = id.to_string();
    tokio::spawn(async move {
        let mut late: Option<HashSet<String>> = None;
        for is_last in [false, true] {
            let bridge = match Bridge::read(&engine.db, &id).await {
                Ok(Some(bridge)) if bridge.group.update_topic => bridge,
                Ok(_) => return,
                Err(error) => {
                    tracing::warn!(%error, "pont entre salons illisible");
                    return;
                }
            };
            let refused = write_lists(&engine.db, &bridge, late.as_ref(), shown).await;
            if refused.is_empty() || is_last {
                return;
            }
            late = Some(refused);
            tokio::time::sleep(BETWEEN_TRIES).await;
        }
    });
}

/// Takes the list out of the description of channels that left a bridge, aside.
pub(super) fn clear(members: Vec<linked::Model>) {
    tokio::spawn(async move {
        for is_last in [false, true] {
            let mut late = false;
            for member in &members {
                let cleared = describe(&member.guild_id, &member.channel_id, without_list).await;
                if let Err(error) = cleared {
                    let channel_id = &member.channel_id;
                    tracing::warn!(%error, %channel_id, "description d'un salon non nettoyée");
                    late |= matches!(error, DiscordError::Unavailable(_));
                }
            }
            if !late || is_last {
                return;
            }
            tokio::time::sleep(BETWEEN_TRIES).await;
        }
    });
}
