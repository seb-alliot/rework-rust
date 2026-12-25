//! Server tags: how many members wear a Discord tag, this server's or
//! another's, the servers those tags come from, and who wears them. Counted
//! now: the period doesn't touch it, only whether the bots are in.
use runique::prelude::*;

use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use server_analytics_frame::{
    drawing::{
        chart_card::{SERIES, SERIES_NEUTRAL, written_number},
        parts::{Shares, share_of},
    },
    overview::Ask,
};
use tools::{
    figures::measures::Figure,
    page::page_links::server_sheet,
    writing::translated_texts::{percent, text, text_with},
};

/// The page's policy refuses the images of anyone else.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// What the bot answers to `/analytics/server-tags`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    total_members: f64,
    tagged_members: f64,
    own_guild_tagged: f64,
    external_tagged: f64,
    untagged_members: f64,
    server_count: f64,
    own_guild: OwnGuild,
    servers: Vec<ServerAnswer>,
    members: Vec<MemberAnswer>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OwnGuild {
    tag: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ServerAnswer {
    guild_id: String,
    name: Option<String>,
    icon_url: Option<String>,
    tag: Option<String>,
    badge_url: Option<String>,
    count: f64,
    share: f64,
    is_own_guild: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct MemberAnswer {
    user_id: String,
    name: String,
    username: Option<String>,
    avatar_url: Option<String>,
    tag: String,
    badge_url: Option<String>,
    server_id: String,
    server_name: Option<String>,
}

/// What `components/analytics/server_tags.html` shows.
#[derive(Serialize)]
pub struct ServerTags {
    figures: Vec<Figure>,
    shares: Shares,
    servers: Vec<Server>,
    members_description: String,
    /// The servers the list of members is narrowed to.
    choices: Vec<Choice>,
    members: Vec<Wearer>,
}

#[derive(Serialize)]
struct Server {
    label: String,
    sheet: Option<String>,
    initials: String,
    icon: Option<String>,
    sub: String,
    value: String,
    /// The length of its bar, in percent.
    percent: f64,
    color: &'static str,
    tag: Option<String>,
    badge: String,
}

#[derive(Serialize)]
struct Choice {
    id: String,
    label: String,
}

#[derive(Serialize)]
struct Wearer {
    member: ShownMember,
    sheet: Option<String>,
    server: String,
    server_id: String,
    tag: String,
    badge: String,
    /// What the search reads, in lower case.
    searched: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<ServerTags> {
    let path = if ask.settings.include_bots {
        "/analytics/server-tags?includeBots=1"
    } else {
        "/analytics/server-tags"
    };
    let answer = ask.visit.ask_bot::<Answer>(path).await?;
    let most = answer
        .servers
        .iter()
        .map(|server| server.count)
        .fold(1.0, f64::max);
    let mut tagged = Figure::new("anx_tags_kpi_tagged", written_number(answer.tagged_members));
    if answer.total_members > 0.0 {
        tagged = tagged.hint(percent(
            share_of(answer.tagged_members, answer.total_members),
            1,
        ));
    }
    Some(ServerTags {
        figures: vec![
            tagged,
            Figure::new("anx_tags_kpi_own", written_number(answer.own_guild_tagged))
                .hint(answer.own_guild.tag.clone().unwrap_or_default()),
            Figure::new(
                "anx_tags_kpi_external",
                written_number(answer.external_tagged),
            ),
            Figure::new("anx_tags_kpi_servers", written_number(answer.server_count)),
        ],
        shares: Shares::of(vec![
            (
                text("anx_tags_share_own"),
                SERIES[0],
                answer.own_guild_tagged,
            ),
            (
                text("anx_tags_share_external"),
                SERIES[1],
                answer.external_tagged,
            ),
            (
                text("anx_tags_share_none"),
                SERIES_NEUTRAL,
                answer.untagged_members,
            ),
        ]),
        servers: answer
            .servers
            .iter()
            .map(|server| {
                let label = server.name.clone().unwrap_or_else(|| {
                    text_with("anx_tags_private_server", &[("id", &server.guild_id)])
                });
                let share = format!("{}%", server.share);
                Server {
                    sheet: server_sheet(ask.visit.guild_id(), &server.guild_id),
                    initials: initials(&label),
                    label,
                    icon: discord_image(server.icon_url.as_deref()),
                    sub: match &server.tag {
                        Some(tag) if !tag.is_empty() => format!("{tag} · {share}"),
                        _ => share,
                    },
                    value: written_number(server.count),
                    percent: (server.count / most * 100.0).clamp(1.5, 100.0),
                    color: if server.is_own_guild {
                        SERIES[0]
                    } else {
                        SERIES[1]
                    },
                    tag: server.tag.clone().filter(|tag| !tag.is_empty()),
                    badge: discord_image(server.badge_url.as_deref()).unwrap_or_default(),
                }
            })
            .collect(),
        members_description: text_with(
            "anx_tags_members_desc",
            &[("count", &written_number(answer.tagged_members))],
        ),
        choices: answer
            .servers
            .iter()
            .map(|server| Choice {
                label: format!(
                    "{} ({})",
                    server.name.as_deref().unwrap_or(&server.guild_id),
                    server.count
                ),
                id: server.guild_id.clone(),
            })
            .collect(),
        members: answer
            .members
            .iter()
            .map(|wearer| {
                let server = wearer
                    .server_name
                    .clone()
                    .unwrap_or_else(|| wearer.server_id.clone());
                Wearer {
                    sheet: server_sheet(ask.visit.guild_id(), &wearer.server_id),
                    member: members.show(
                        &wearer.user_id,
                        Some(&wearer.name),
                        wearer.avatar_url.as_deref(),
                    ),
                    searched: [
                        wearer.name.as_str(),
                        wearer.username.as_deref().unwrap_or_default(),
                        wearer.tag.as_str(),
                        wearer.server_name.as_deref().unwrap_or_default(),
                    ]
                    .join("\n")
                    .to_lowercase(),
                    server,
                    server_id: wearer.server_id.clone(),
                    tag: wearer.tag.clone(),
                    badge: discord_image(wearer.badge_url.as_deref()).unwrap_or_default(),
                }
            })
            .collect(),
    })
}

fn discord_image(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES))
        .map(str::to_string)
}

/// The first letters of the two first words, or the two first letters.
fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let letters: String = match (words.next(), words.next()) {
        (Some(first), Some(second)) => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
        _ => name.chars().take(2).collect(),
    };
    if letters.is_empty() {
        "SV".to_string()
    } else {
        letters.to_uppercase()
    }
}
