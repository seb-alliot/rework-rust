//! What the member picks from in the forms: the server's channels, its staff.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    page::{member_visit::Visit, page_links::server_sheet},
    people::initial_avatars::DISCORD_IMAGES,
    writing::translated_texts::text,
};
use base::{
    cache::member_directory::ServerTag, common::writing::format::is_discord_id,
    discord::server_content::server,
};
use guild_channels as channels;
use guild_members::directory::identities;
use guild_staff as staff;

/// As `forms/searchable_select.html` and `forms/multi_select.html` take it.
#[derive(Clone, Deserialize, Serialize)]
pub struct Choice {
    pub id: String,
    pub name: String,
}

/// `choices`, with the saved ones they lack: a form would otherwise erase them
/// when it is saved, after Discord didn't answer for instance.
pub fn with_missing_choices(
    mut choices: Vec<Choice>,
    saved: &[&Option<String>],
    gone: &str,
) -> Vec<Choice> {
    for id in saved.iter().copied().flatten() {
        if !choices.iter().any(|choice| choice.id == *id) {
            choices.push(Choice {
                id: id.clone(),
                name: format!("{gone} {id}").trim().to_string(),
            });
        }
    }
    choices
}

/// A choice of a filter form: `components/forms/filter_select.html`.
#[derive(Serialize)]
pub struct Select {
    pub name: &'static str,
    pub label: String,
    pub options: Vec<SelectOption>,
}

#[derive(Serialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub picked: bool,
}

impl SelectOption {
    /// `name`: its text.
    pub fn of(value: &str, name: &str, picked: bool) -> Self {
        Self {
            value: value.to_owned(),
            label: text(name),
            picked,
        }
    }
}

/// The name of the channel `id`, or the id for one Discord doesn't list.
pub fn channel_name(id: &str, channels: &[Choice]) -> String {
    channels
        .iter()
        .find(|channel| channel.id == id)
        .map_or_else(|| format!("#{id}"), |channel| channel.name.clone())
}

/// `/members/identities`, as the bot answers it.
#[derive(Deserialize)]
struct Identities {
    identities: HashMap<String, Option<Identity>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    server_tag: Option<ServerTag>,
}

/// The same as `components/data/server_tag.html` takes it.
#[derive(Serialize)]
pub struct ShownTag {
    pub text: String,
    pub badge_url: String,
    /// The sheet of the server it comes from.
    pub sheet: Option<String>,
}

impl Identity {
    pub fn tag(&self, guild_id: &str) -> Option<ShownTag> {
        self.server_tag.as_ref().map(|worn| ShownTag {
            text: worn.tag.clone(),
            badge_url: worn
                .badge_url
                .clone()
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .unwrap_or_default(),
            sheet: server_sheet(guild_id, &worn.guild_id),
        })
    }
}

/// The most members the bot names at once.
const MOST_NAMED: usize = 100;

/// The members of these ids; those Discord doesn't know are left out.
pub async fn members(visit: &Visit, ids: &[&str]) -> HashMap<String, Identity> {
    let mut asked: Vec<&str> = ids.iter().copied().filter(|id| is_discord_id(id)).collect();
    asked.sort_unstable();
    asked.dedup();
    asked.truncate(MOST_NAMED);
    if asked.is_empty() {
        return HashMap::new();
    }
    read_answer::<Identities>(async {
        let path = format!("/members/identities?ids={}", asked.join(","));
        identities::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
    })
    .await
    .into_iter()
    .flat_map(|answer| answer.identities)
    .filter_map(|(id, identity)| Some((id, identity?)))
    .collect()
}

/// A color that may be left unpicked: `components/forms/optional_color.html`.
#[derive(Serialize)]
pub struct Color {
    pub name: &'static str,
    pub label: String,
    pub value: String,
    pub usual: &'static str,
}

/// The channels the bot may write in; `None` when Discord doesn't answer.
pub async fn writable_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    Some(named(&channels::writable(server), "#").collect())
}

/// A channel of Discord with the sign of its kind before its name.
pub fn with_sign(channel: &Value) -> Choice {
    let sign = match channel["type"].as_str() {
        Some("voice") => "🔊",
        Some("forum") => "💬",
        Some("media") => "📷",
        Some("thread") => "🧵",
        Some("announcement") => "📢",
        _ => "#",
    };
    Choice {
        id: channel["id"].as_str().unwrap_or_default().to_string(),
        name: format!("{sign} {}", channel["name"].as_str().unwrap_or_default()),
    }
}

/// The channels a thread or a message of the bot can be pinned in: written ones,
/// announcements included; `None` when Discord doesn't answer.
pub async fn text_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    let channels: Vec<Value> = channels::writable(server)
        .into_iter()
        .filter(|channel| matches!(channel["type"].as_str(), Some("text" | "announcement")))
        .collect();
    Some(named(&channels, "#").collect())
}

/// The channels members talk in; `None` when Discord doesn't answer.
pub async fn voice_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    Some(named(&channels::voice(server), "🔊 ").collect())
}

/// The channels the bot may write in, and the categories.
#[derive(Default)]
pub struct Places {
    pub channels: Vec<Choice>,
    pub categories: Vec<Choice>,
}

/// `None` when Discord doesn't answer.
pub async fn places(visit: &Visit) -> Option<Places> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    Some(Places {
        channels: named(&channels::writable(server), "#").collect(),
        categories: named(&channels::categories(server), "📁 ").collect(),
    })
}

/// The categories, then the channels; `None` when Discord doesn't answer.
pub async fn categories_and_channels(visit: &Visit) -> Option<Vec<Choice>> {
    let Places {
        channels,
        categories,
    } = places(visit).await?;
    Some(categories.into_iter().chain(channels).collect())
}

fn named(channels: &[Value], mark: &str) -> impl Iterator<Item = Choice> {
    let text_of = |channel: &Value, key: &str| {
        channel
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    channels.iter().map(move |channel| Choice {
        id: text_of(channel, "id"),
        name: format!("{mark}{}", text_of(channel, "name")),
    })
}

/// The server's roles, the highest first; `None` when Discord doesn't answer.
pub async fn roles(visit: &Visit) -> Option<Vec<Choice>> {
    let server = server::server(visit.guild_id()).await.ok()?;
    let server = server.as_ref().as_ref()?;
    let mut roles: Vec<_> = server
        .roles
        .iter()
        .filter(|role| !server.is_everyone(role))
        .collect();
    roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    let choices = roles.into_iter().map(|role| Choice {
        id: role.id.clone(),
        name: format!("@{}", role.name),
    });
    Some(choices.collect())
}

/// `/staff/members`, as the bot answers it.
#[derive(Deserialize)]
struct Staff {
    members: Vec<StaffMember>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StaffMember {
    user_id: String,
    display_name: Option<String>,
    username: Option<String>,
}

/// The staff, empty for who may not see it.
pub async fn staff(visit: &Visit) -> Vec<Choice> {
    let staff = read_answer::<Staff>(staff::team::members::read(
        visit.engine(),
        visit.member.clone(),
    ))
    .await;
    staff
        .into_iter()
        .flat_map(|staff| staff.members)
        .filter(|member| is_discord_id(&member.user_id))
        .map(|member| Choice {
            name: member
                .display_name
                .or(member.username)
                .unwrap_or_else(|| member.user_id.clone()),
            id: member.user_id,
        })
        .collect()
}
