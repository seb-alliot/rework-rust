//! `GET /starboard`: the settings, the figures of the last month, and what
//! would keep the bot from publishing.
mod answers;

pub use answers::{
    BlockedMember, ListedChannel, OverviewAnswer, OverviewStats, RankedAuthor, ShownMessageLabels,
};
use chrono::{NaiveDateTime, TimeDelta};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use super::{PICTURE, STARBOARD, entries_as_json, settings};
use base::{
    cache::server_language,
    common::{database::db::now, web::response::Failure, writing::format::iso_date},
    discord::{
        people::identities,
        rights::{
            bot_rights::{self, BotRights},
            permissions::{ADD_REACTIONS, EMBED_LINKS, SEND_MESSAGES, VIEW_CHANNEL},
        },
        server_content::server::{self, Server},
    },
};
use entities_progression::{
    starboard_config as config,
    starboard_entry::{Column, Entity, Model},
};
use guild_core::{access::InGuild, features::sections::Sections, language};

const RECENT_DAYS: i64 = 30;
const TOP_MESSAGES: u64 = 5;
const TOP_CHANNELS: u64 = 5;
const TOP_AUTHORS: u64 = 10;

/// What the bot needs to publish a message.
const NEEDED: [(&str, u128); 3] = [
    ("ViewChannel", VIEW_CHANNEL),
    ("SendMessages", SEND_MESSAGES),
    ("EmbedLinks", EMBED_LINKS),
];
/// The same when it starts the votes itself.
const NEEDED_TO_VOTE: [(&str, u128); 4] = [
    ("ViewChannel", VIEW_CHANNEL),
    ("SendMessages", SEND_MESSAGES),
    ("EmbedLinks", EMBED_LINKS),
    ("AddReactions", ADD_REACTIONS),
];

/// The messages of the last month the staff didn't take off.
fn recent() -> Condition {
    Condition::all()
        .add(Column::CreatedAt.gte(now() - TimeDelta::days(RECENT_DAYS)))
        .add(Column::BlockedAt.is_null())
}

/// Of the last month: how many messages, the sum of their best scores and the
/// highest one; then how many are on the board now, and when the last came.
type Figures = (i64, Option<i64>, Option<i32>, i64, Option<NaiveDateTime>);

/// The bot asks for these figures in four readings.
async fn figures(db: &ADb, guild_id: &str) -> Result<Figures, DbErr> {
    let still_there = Condition::all().add(Column::BlockedAt.is_null());
    let on_board = Condition::all().add(Column::StarMessageId.is_not_null());
    let peak = || Expr::col(Column::PeakScore);
    let counted: Option<Figures> = Entity::find()
        .select_only()
        .expr_as(Func::count(Expr::col(Asterisk)).filter(recent()), "posted")
        .expr_as(Func::sum(peak()).filter(recent()), "peaks")
        .expr_as(Func::max(peak()).filter(recent()), "highest")
        .expr_as(Func::count(Expr::col(Asterisk)).filter(on_board), "board")
        .expr_as(
            Func::max(Expr::col(Column::CreatedAt)).filter(still_there),
            "last",
        )
        .filter(Column::GuildId.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    Ok(counted.unwrap_or_default())
}

async fn best_messages(db: &ADb, guild_id: &str) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(recent())
        .order_by_desc(Column::PeakScore)
        .order_by_desc(Column::Id)
        .limit(TOP_MESSAGES)
        .all(db)
        .await
}

/// The channels the most messages came from, and how many.
async fn channels(db: &ADb, guild_id: &str) -> Result<Vec<(String, i64)>, DbErr> {
    Entity::find()
        .select_only()
        .column(Column::ChannelId)
        .column_as(Column::Id.count(), "messages")
        .filter(Column::GuildId.eq(guild_id))
        .filter(recent())
        .group_by(Column::ChannelId)
        .order_by_desc(Column::Id.count())
        .limit(TOP_CHANNELS)
        .into_tuple()
        .all(db)
        .await
}

/// The authors the most often on the board: who, how many messages, and their
/// best score, which decides between equals.
async fn authors(db: &ADb, guild_id: &str) -> Result<Vec<(String, i64, i32)>, DbErr> {
    Entity::find()
        .select_only()
        .column(Column::AuthorId)
        .column_as(Column::Id.count(), "messages")
        .column_as(Column::PeakScore.max(), "best")
        .filter(Column::GuildId.eq(guild_id))
        .filter(recent())
        .group_by(Column::AuthorId)
        .order_by_desc(Column::Id.count())
        .order_by_desc(Column::PeakScore.max())
        .limit(TOP_AUTHORS)
        .into_tuple()
        .all(db)
        .await
}

/// Whether the channel is there, and what the bot lacks in it. Neither without
/// a channel, or when Discord doesn't show the server.
fn health(
    server: Option<&Server>,
    bot: Option<&BotRights>,
    channel_id: Option<&str>,
    starts_votes: bool,
) -> Value {
    let channel_id = channel_id.filter(|channel_id| !channel_id.is_empty());
    let (Some(server), Some(channel_id)) = (server, channel_id) else {
        return json!({ "channelFound": null, "missingPermissions": [] });
    };
    if server.channel(channel_id).is_none() {
        return json!({ "channelFound": false, "missingPermissions": [] });
    }
    let needed: &[_] = if starts_votes {
        &NEEDED_TO_VOTE
    } else {
        &NEEDED
    };
    let missing = bot.map(|bot| bot.lacks_in(server, channel_id, needed));
    json!({ "channelFound": true, "missingPermissions": missing.unwrap_or_default() })
}

/// The words of the message on Discord, `{up}` and `{down}` left to fill.
fn message_labels(lang: Lang) -> ShownMessageLabels<'static> {
    ShownMessageLabels {
        locale: lang.code(),
        jump_button: lang.get("bot.starboard_jump_button"),
        footer_votes: lang.get("bot.starboard_footer_votes"),
        attachments_field: lang.get("bot.starboard_attachments_field"),
    }
}

/// `GET /starboard`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, STARBOARD).await?;
    let guild_id = member.guild_id.as_str();

    let (saved, figures, best, channels, authors) = tokio::try_join!(
        config::Entity::find_by_id(guild_id.to_string()).one(db),
        figures(db, guild_id),
        best_messages(db, guild_id),
        channels(db, guild_id),
        authors(db, guild_id),
    )?;
    let saved = saved.as_ref();
    let tiers = saved.map_or_else(Vec::new, |saved| settings::tiers(&saved.tiers));
    let blocked = saved.and_then(|saved| saved.blocked_user_ids.as_deref());
    let blocked = blocked.unwrap_or_default();
    let user_ids = identities::once_each(
        blocked
            .iter()
            .chain(authors.iter().map(|(author_id, ..)| author_id))
            .map(String::as_str),
    );
    let chosen = server_language::chosen(&engine, guild_id).await;
    let (known, best, asked, bot, lang) = tokio::join!(
        identities::of_members(db, guild_id, &user_ids, PICTURE),
        entries_as_json(db, guild_id, &best),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
        language::spoken(guild_id, chosen.as_deref()),
    );
    let (known, best) = (known?, best?);
    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);

    let out_of_reach: Vec<&str> = match (server, &bot) {
        (Some(server), Some(bot)) => tiers
            .iter()
            .map(|(_, role_id)| role_id.as_str())
            .filter(|role_id| !bot.can_give(server, role_id))
            .collect(),
        _ => Vec::new(),
    };
    let channels: Vec<_> = channels
        .iter()
        .map(|(channel_id, count)| ListedChannel {
            channel_id,
            count: *count,
        })
        .collect();
    let authors: Vec<_> = authors
        .iter()
        .map(|(author_id, count, best)| {
            let (name, picture) = identities::name_and_picture(&known, author_id);
            RankedAuthor {
                author_id,
                name,
                avatar_url: picture,
                count: *count,
                best_score: *best,
            }
        })
        .collect();
    let blocked: Vec<_> = blocked
        .iter()
        .map(|user_id| {
            let (name, picture) = identities::name_and_picture(&known, user_id);
            BlockedMember {
                user_id,
                name,
                avatar_url: picture,
            }
        })
        .collect();
    let (posted, peaks, highest, on_board, last) = figures;
    let health = health(
        server,
        bot.as_ref(),
        saved.and_then(|saved| saved.channel_id.as_deref()),
        saved.is_none_or(|saved| saved.auto_react_embed),
    );
    Ok(Json(OverviewAnswer {
        config: settings::settings_as_json(saved, &tiers),
        stats: OverviewStats {
            posted_recent: posted,
            avg_peak_recent: peaks.map(|peaks| peaks as f64 / posted as f64),
            best_peak_recent: highest,
            on_board,
            last_posted_at: last.as_ref().map(iso_date),
        },
        top_entries: best,
        channel_stats: channels,
        top_authors: authors,
        health,
        message_labels: message_labels(lang),
        unmanageable_tier_role_ids: out_of_reach,
        blocked_members: blocked,
    })
    .into_response())
}
