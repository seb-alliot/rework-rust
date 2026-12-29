//! Server tags: how many members wear a Discord tag, this server's or
//! another's, the servers those tags come from, and who wears them. Counted
//! now: the period doesn't touch it, only whether the bots are in.
use runique::prelude::*;

use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use guild_analytics::tagged_servers::wearers;
use server_analytics_frame::{
    drawing::{
        chart_card::{SERIES, SERIES_NEUTRAL, written_number},
        parts::{Shares, share_of},
    },
    overview::Ask,
};
use tools::{
    answers::route_answers::{query_in, read_answer},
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

/// `None` when the statistics can't be read.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<ServerTags> {
    let path = if ask.settings.include_bots {
        "/analytics/server-tags?includeBots=1"
    } else {
        "/analytics/server-tags"
    };
    let answer = read_answer::<Answer>(async {
        wearers::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(path)?,
        )
        .await
    })
    .await?;
    let most = answer
        .servers
        .iter()
        .map(|server| server.count)
        .fold(1.0, f64::max);
    let guild_id = ask.visit.guild_id();
    Some(ServerTags {
        figures: figures(&answer),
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
        servers: answer
            .servers
            .into_iter()
            .map(|server| server_shown(server, most, guild_id))
            .collect(),
        members: answer
            .members
            .into_iter()
            .map(|wearer| wearer_shown(wearer, members, guild_id))
            .collect(),
    })
}

fn figures(answer: &Answer) -> Vec<Figure> {
    let mut tagged = Figure::new("anx_tags_kpi_tagged", written_number(answer.tagged_members));
    if answer.total_members > 0.0 {
        tagged = tagged.hint(percent(
            share_of(answer.tagged_members, answer.total_members),
            1,
        ));
    }
    vec![
        tagged,
        Figure::new("anx_tags_kpi_own", written_number(answer.own_guild_tagged))
            .hint(answer.own_guild.tag.clone().unwrap_or_default()),
        Figure::new(
            "anx_tags_kpi_external",
            written_number(answer.external_tagged),
        ),
        Figure::new("anx_tags_kpi_servers", written_number(answer.server_count)),
    ]
}

/// `most`: how many members wear the tag of the first server.
fn server_shown(server: ServerAnswer, most: f64, guild_id: &str) -> Server {
    let label = server
        .name
        .unwrap_or_else(|| text_with("anx_tags_private_server", &[("id", &server.guild_id)]));
    let share = format!("{}%", server.share);
    let tag = server.tag.filter(|tag| !tag.is_empty());
    Server {
        sheet: server_sheet(guild_id, &server.guild_id),
        initials: initials(&label),
        label,
        icon: discord_image(server.icon_url),
        sub: match &tag {
            Some(tag) => format!("{tag} · {share}"),
            None => share,
        },
        value: written_number(server.count),
        percent: (server.count / most * 100.0).clamp(1.5, 100.0),
        color: if server.is_own_guild {
            SERIES[0]
        } else {
            SERIES[1]
        },
        tag,
        badge: discord_image(server.badge_url).unwrap_or_default(),
    }
}

fn wearer_shown(wearer: MemberAnswer, members: &MemberFiles<'_>, guild_id: &str) -> Wearer {
    Wearer {
        sheet: server_sheet(guild_id, &wearer.server_id),
        member: members.show(
            &wearer.user_id,
            Some(&wearer.name),
            wearer.avatar_url.as_deref(),
        ),
        searched: [
            wearer.name.as_str(),
            wearer.username.as_deref().unwrap_or_default(),
            &wearer.tag,
            wearer.server_name.as_deref().unwrap_or_default(),
        ]
        .join("\n")
        .to_lowercase(),
        server: wearer
            .server_name
            .unwrap_or_else(|| wearer.server_id.clone()),
        server_id: wearer.server_id,
        tag: wearer.tag,
        badge: discord_image(wearer.badge_url).unwrap_or_default(),
    }
}

fn discord_image(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES))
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
