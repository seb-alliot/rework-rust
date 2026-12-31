//! What the other servers of the instance decided about the member: their sanctions, and
//! the accounts they linked to theirs.
// Bot: crossServerSanctionService.ts; crossServerLinkService.ts.
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::t};

use super::About;
use crate::double_accounts::evidence::cross_server::{self, MOST_SHOWN, Partner};
use base_discord_people::identities::of_servers;
use base_writing::{
    format::IsoDate,
    sent_values::{cut_text, length},
};
use entities_sanctions::{
    linked_account as link,
    sanction::{Column, Entity, SanctionStatus, SanctionType},
};
use entities_servers::member_profile as profile;

const RECENT: u64 = 8;
const LONGEST_REASON: usize = 280;
const LONGEST_LINK_REASON: usize = 200;
const SERVERS_OF_LINK: usize = 8;
const ICON: u16 = 64;

/// Every kind of sanction, which the answer always counts.
const KINDS: [SanctionType; 7] = [
    SanctionType::Warn,
    SanctionType::Kick,
    SanctionType::Timeout,
    SanctionType::TempBan,
    SanctionType::Ban,
    SanctionType::Softban,
    SanctionType::Jail,
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sanctions {
    /// Whether the server shares what it decides.
    pub enabled: bool,
    pub server_count: usize,
    pub total: i64,
    pub breakdown: HashMap<&'static str, i64>,
    pub recent: Vec<Recent>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recent {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub status: &'static str,
    pub duration_seconds: Option<i32>,
    pub reason: String,
    pub created_at: IsoDate,
    pub guild_id: String,
    pub guild_name: String,
}

/// A recent sanction as the database gives it.
type Row = (
    SanctionType,
    SanctionStatus,
    Option<i32>,
    String,
    NaiveDateTime,
    String,
);

/// The sanctions of `accounts` on the other servers that share theirs.
pub async fn sanctions(db: &ADb, guild_id: &str, accounts: &[String]) -> Result<Sanctions, DbErr> {
    let servers = cross_server::sharing_servers(db, guild_id).await?;
    let mut found = Sanctions {
        enabled: servers.is_some(),
        server_count: 0,
        total: 0,
        breakdown: KINDS.iter().map(|kind| (kind.db_value(), 0)).collect(),
        recent: Vec::new(),
    };
    let servers = servers.unwrap_or_default();
    if servers.is_empty() {
        return Ok(found);
    }
    let elsewhere = Condition::all()
        .add(Column::GuildId.is_in(servers))
        .add(Column::TargetUserId.is_in(accounts.iter().map(String::as_str)));
    let counted = Entity::find()
        .select_only()
        .columns([Column::GuildId, Column::Kind])
        .column_as(Column::Id.count(), "given")
        .filter(elsewhere.clone())
        .group_by(Column::GuildId)
        .group_by(Column::Kind)
        .into_tuple::<(String, SanctionType, i64)>()
        .all(db);
    let recent = Entity::find()
        .filter(elsewhere)
        .order_by_desc(Column::CreatedAt)
        .limit(RECENT)
        .select_only()
        .columns([
            Column::Kind,
            Column::Status,
            Column::DurationSeconds,
            Column::Reason,
            Column::CreatedAt,
            Column::GuildId,
        ])
        .into_tuple::<Row>()
        .all(db);
    let (counted, recent) = tokio::try_join!(counted, recent)?;

    let mut servers: HashSet<&str> = HashSet::new();
    for (server_id, kind, given) in &counted {
        *found.breakdown.entry(kind.db_value()).or_default() += given;
        found.total += given;
        servers.insert(server_id);
    }
    found.server_count = servers.len();
    let names = names_of(recent.iter().map(|(.., server_id)| server_id.as_str())).await;
    let recent = recent.into_iter();
    found.recent = recent
        .map(
            |(kind, status, duration_seconds, reason, given_at, server_id)| Recent {
                kind: kind.db_value(),
                status: status.db_value(),
                duration_seconds,
                reason: shortened(&reason, LONGEST_REASON),
                created_at: IsoDate(given_at),
                guild_name: name_of(&names, &server_id),
                guild_id: server_id,
            },
        )
        .collect();
    Ok(found)
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Links {
    enabled: bool,
    server_count: usize,
    suggestions: Vec<Suggested>,
}

/// An account linked to the member's on other servers, which the staff may link here.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Suggested {
    user_id: String,
    user_tag: Option<String>,
    avatar_url: Option<String>,
    present_on_guild: bool,
    already_linked_here: bool,
    server_count: usize,
    manual_count: usize,
    guilds: Vec<LinkedOn>,
    score: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkedOn {
    guild_id: String,
    guild_name: String,
    #[serde(rename = "type")]
    kind: &'static str,
    status: &'static str,
    reason: Option<String>,
    linked_at: IsoDate,
}

pub(super) async fn links(about: About<'_>) -> Result<Links, DbErr> {
    let user_id = about.user_id;
    let partners = cross_server::partners(about.db, about.guild_id, &[user_id]).await?;
    let Some(mut partners) = partners else {
        return Ok(Links::default());
    };
    let mut partners = partners.remove(user_id).unwrap_or_default();
    partners.retain(|partner| partner.score() > 0);
    if partners.is_empty() {
        return Ok(Links {
            enabled: true,
            ..Links::default()
        });
    }
    let ids: Vec<&str> = partners.iter().map(|partner| &*partner.user_id).collect();
    let profiles = search!(profile::Entity =>
        GuildId eq about.data_id, UserId in (ids))
    .all(about.db);
    let (profiles, linked) = tokio::try_join!(profiles, linked_here(about, &ids))?;
    let mut profiles: HashMap<String, profile::Model> = profiles
        .into_iter()
        .map(|profile| (profile.user_id.clone(), profile))
        .collect();

    let servers: HashSet<&str> = partners
        .iter()
        .flat_map(|partner| partner.links.iter().map(|link| &*link.guild_id))
        .collect();
    let server_count = servers.len();
    // Not linked here yet first: that is what is left to do.
    partners.sort_by_key(|partner| {
        let is_linked = linked.contains(&partner.user_id);
        (is_linked, std::cmp::Reverse(partner.score()))
    });
    partners.truncate(MOST_SHOWN);
    let shown = partners.iter().flat_map(shown_links);
    let names = names_of(shown.map(|link| &*link.guild_id)).await;
    let suggestions = partners.iter().map(|partner| {
        let profile = profiles.remove(&partner.user_id);
        let guilds = shown_links(partner).map(|link| LinkedOn {
            guild_id: link.guild_id.clone(),
            guild_name: name_of(&names, &link.guild_id),
            kind: link.kind.db_value(),
            status: link.status.db_value(),
            reason: link
                .reason
                .as_deref()
                .filter(|reason| !reason.is_empty())
                .map(|reason| shortened(reason, LONGEST_LINK_REASON)),
            linked_at: IsoDate(link.linked_at),
        });
        Suggested {
            user_id: partner.user_id.clone(),
            already_linked_here: linked.contains(&partner.user_id),
            server_count: partner.server_count(),
            manual_count: partner.made_by_hand(),
            guilds: guilds.collect(),
            score: partner.score(),
            present_on_guild: profile
                .as_ref()
                .is_some_and(|profile| profile.guild_left_at.is_none()),
            avatar_url: profile
                .as_ref()
                .and_then(|profile| profile.avatar_url.clone()),
            user_tag: profile
                .and_then(|known| known.display_name.or(known.user_tag).or(known.username)),
        }
    });
    Ok(Links {
        enabled: true,
        server_count,
        suggestions: suggestions.collect(),
    })
}

fn shown_links(partner: &Partner) -> impl Iterator<Item = &cross_server::Elsewhere> {
    partner.links.iter().take(SERVERS_OF_LINK)
}

/// Those of `others` a link already ties to the member here, whatever became of it.
async fn linked_here(about: About<'_>, others: &[&str]) -> Result<HashSet<String>, DbErr> {
    let links = link::Entity::find()
        .filter(link::Column::GuildId.eq(about.data_id))
        .filter(super::accounts::between(about.user_id, others))
        .select_only()
        .columns([link::Column::User1Id, link::Column::User2Id])
        .into_tuple::<(String, String)>()
        .all(about.db)
        .await?;
    let ends = links
        .into_iter()
        .flat_map(|(first, second)| [first, second]);
    Ok(ends.filter(|end| end != about.user_id).collect())
}

type Names = HashMap<String, (String, Option<String>)>;

async fn names_of<'a>(servers: impl Iterator<Item = &'a str>) -> Names {
    let servers: HashSet<&str> = servers.collect();
    let servers: Vec<&str> = servers.into_iter().collect();
    of_servers(&servers, ICON).await
}

fn name_of(names: &Names, server_id: &str) -> String {
    let known = names.get(server_id).map(|(name, _)| name.clone());
    known.unwrap_or_else(|| t("api.unknown_server").into_owned())
}

fn shortened(text: &str, longest: usize) -> String {
    if length(text) > longest {
        format!("{}…", cut_text(text, longest))
    } else {
        text.to_string()
    }
}
