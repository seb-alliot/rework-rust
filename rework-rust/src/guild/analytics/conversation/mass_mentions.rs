//! `GET /analytics/conversation/mentions`: what follows a mass mention (`@everyone`,
//! `@here`, a role): the messages, the active members and the departures of the hour
//! after, against the hour before. The bot measures them, one hour after each mention.
use runique::prelude::*;

use crate::{
    Asked, discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::{periods::Range, scope::Scope},
    remembered_channels::channel_names,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_measures::mass_ping_stat::{Column, Entity, Model};
use guild_core::access::InGuild;

const KEPT_SECONDS: u64 = 300;
/// The mentions read for a period, the latest first.
const MOST_READ: u64 = 5000;
/// The latest ones, shown one by one.
const MOST_SHOWN: usize = 30;
const KINDS: [&str; 3] = ["everyone", "here", "role"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MentionsAnswer<'a> {
    pub total: Followed,
    pub by_kind: Vec<FollowedKind>,
    pub recent: Vec<ListedMention<'a>>,
}

/// What followed some mentions: means by mention, and the departures added up. Those the
/// bot has no hour before for are left out of the comparison.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Followed {
    pub pings: usize,
    pub compared: usize,
    pub messages_before: Option<f64>,
    pub messages_after: Option<f64>,
    pub active_before: Option<f64>,
    pub active_after: Option<f64>,
    pub leaves_before: i64,
    pub leaves_after: i64,
}

#[derive(Serialize)]
pub struct FollowedKind {
    pub kind: &'static str,
    #[serde(flatten)]
    pub followed: Followed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedMention<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub sent_at: String,
    pub channel_id: &'a str,
    pub channel_name: Option<&'a str>,
    pub messages_before: Option<i32>,
    pub messages_after: i32,
    pub active_before: Option<i32>,
    pub active_after: i32,
    pub leaves_before: Option<i32>,
    pub leaves_after: i32,
}

/// `GET /analytics/conversation/mentions`, over the period and the channels asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    let cache_key = format!(
        "guild:{guild_id}:analytics:conversation:mentions:{}",
        scope.cache_key(&range)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (start, over) = range.instants();
        // They stay with their own server, even inside a network.
        let mentions: Vec<Model> = search!(Entity =>
            GuildId eq guild_id, SentAt gte start, SentAt lt over, desc SentAt)
        .into_select()
        .filter(scope.of_channels(Expr::col(Column::ChannelId)))
        .limit(MOST_READ)
        .all(db)
        .await?;

        let shown = &mentions[..mentions.len().min(MOST_SHOWN)];
        let (server, answered) = discord_server(guild_id).await;
        let channel_ids = shown.iter().map(|mention| mention.channel_id.as_str());
        let names = channel_names(db, guild_id, (*server).as_ref(), channel_ids).await?;
        let by_kind = KINDS.into_iter().filter_map(|kind| {
            let followed = followed(mentions.iter().filter(|mention| mention.kind == kind));
            (followed.pings > 0).then_some(FollowedKind { kind, followed })
        });
        kept_if(
            &MentionsAnswer {
                total: followed(mentions.iter()),
                by_kind: by_kind.collect(),
                recent: shown
                    .iter()
                    .map(|mention| ListedMention::of(mention, &names))
                    .collect(),
            },
            scope.is_certain && answered,
        )
    })
    .await
}

fn followed<'a>(mentions: impl Iterator<Item = &'a Model>) -> Followed {
    let mentions: Vec<&Model> = mentions.collect();
    let compared: Vec<&Model> = mentions
        .iter()
        .copied()
        .filter(|mention| mention.messages_before.is_some())
        .collect();
    let sum = |count: fn(&Model) -> Option<i32>| -> i64 {
        let counts = compared.iter().map(|mention| count(mention));
        counts.map(|count| i64::from(count.unwrap_or(0))).sum()
    };
    let mean = |count: fn(&Model) -> Option<i32>| {
        (!compared.is_empty()).then(|| sum(count) as f64 / compared.len() as f64)
    };
    Followed {
        pings: mentions.len(),
        compared: compared.len(),
        messages_before: mean(|mention| mention.messages_before),
        messages_after: mean(|mention| Some(mention.messages_after)),
        active_before: mean(|mention| mention.active_before),
        active_after: mean(|mention| Some(mention.active_after)),
        leaves_before: sum(|mention| mention.leaves_before),
        leaves_after: sum(|mention| Some(mention.leaves_after)),
    }
}

impl<'a> ListedMention<'a> {
    fn of(mention: &'a Model, names: &'a HashMap<String, String>) -> Self {
        Self {
            id: &mention.id,
            kind: &mention.kind,
            sent_at: iso_date(&mention.sent_at),
            channel_id: &mention.channel_id,
            channel_name: names.get(&mention.channel_id).map(String::as_str),
            messages_before: mention.messages_before,
            messages_after: mention.messages_after,
            active_before: mention.active_before,
            active_after: mention.active_after,
            leaves_before: mention.leaves_before,
            leaves_after: mention.leaves_after,
        }
    }
}
