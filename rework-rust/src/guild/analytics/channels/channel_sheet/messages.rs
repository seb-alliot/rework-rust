//! What the recorded messages tell: who writes, at what hours, and what was
//! deleted. Nothing of it for a server that doesn't record its messages.
use runique::chrono::{DateTime, Datelike, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::*;
use runique::sea_orm::ExprTrait;
use sea_query::{Asterisk, Func};

use super::{Reading, activity::percent};
use base_writing::format::IsoDate;
use entities_measures::message_log::{Column, Entity};

const AUTHORS_SHOWN: u64 = 25;
const DELETERS_SHOWN: u64 = 5;
const DELETED_SHOWN: u64 = 15;
/// Every time zone is a whole number of quarters of an hour away from UTC.
const QUARTER_SECONDS: i64 = 900;

#[derive(Default, Serialize)]
pub struct Contributors {
    pub available: bool,
    pub items: Vec<Contributor>,
    pub total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contributor {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub avatar_url: Option<String>,
    pub messages: i64,
    pub last_message_at: Option<IsoDate>,
    pub share_pct: f64,
}

#[derive(Default, Serialize)]
pub struct Heatmap {
    pub available: bool,
    /// A row a day, Monday first, and a column an hour.
    pub matrix: Vec<Vec<i64>>,
    pub peak: Option<Peak>,
}

#[derive(Serialize)]
pub struct Peak {
    pub day: usize,
    pub hour: usize,
    pub count: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deletions {
    pub available: bool,
    pub deleted: u64,
    pub edited: u64,
    pub top_deleted: Vec<Deleted>,
    pub recent_deleted: Vec<DeletedMessage>,
}

/// Whose messages were deleted.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deleted {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedMessage {
    pub message_id: String,
    pub author_id: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub content: String,
    pub created_at: IsoDate,
    pub deleted_at: Option<IsoDate>,
    pub has_attachment: bool,
}

/// The messages of the channel over the period.
pub(super) fn recorded(of: Reading<'_>) -> Select<Entity> {
    search!(Entity =>
        GuildId eq of.guild_id, ChannelId eq of.channel_id, CreatedAt gte of.since)
    .into_select()
}

pub(super) async fn people(
    of: Reading<'_>,
    is_logged: bool,
    zone: Tz,
) -> Result<(Contributors, Heatmap), DbErr> {
    if !is_logged {
        return Ok(Default::default());
    }
    let count = || Func::count(Expr::col(Asterisk));
    let by_members = || recorded(of).filter(Column::IsBot.eq(false)).select_only();
    let seconds = Func::cust("date_part").args([Expr::val("epoch"), Expr::col(Column::CreatedAt)]);
    let quarter = Func::cust("floor").arg(Expr::expr(seconds).div(QUARTER_SECONDS as f64));
    // Grouped by its name: the values of an expression are parameters, which
    // would make two of it.
    let (authors, quarters) = tokio::try_join!(
        by_members()
            .column(Column::AuthorId)
            .expr(Column::AuthorName.max())
            .expr(Column::AuthorAvatar.max())
            .expr_as(count(), "total")
            .expr(Column::CreatedAt.max())
            .group_by(Column::AuthorId)
            .order_by_desc(Expr::col("total"))
            .limit(AUTHORS_SHOWN)
            .into_tuple::<(
                String,
                Option<String>,
                Option<String>,
                i64,
                Option<NaiveDateTime>,
            )>()
            .all(of.db),
        by_members()
            .expr_as(quarter, "quarter")
            .expr_as(count(), "total")
            .group_by(Expr::col("quarter"))
            .into_tuple::<(f64, i64)>()
            .all(of.db),
    )?;
    let total = authors.iter().map(|(.., messages, _)| messages).sum();
    let items = authors
        .into_iter()
        .map(
            |(user_id, user_tag, avatar_url, messages, last)| Contributor {
                user_id,
                user_tag,
                avatar_url,
                messages,
                last_message_at: last.map(IsoDate),
                share_pct: percent(messages, total),
            },
        )
        .collect();
    let contributors = Contributors {
        available: true,
        items,
        total,
    };

    let mut matrix = vec![vec![0; 24]; 7];
    for (quarter, count) in quarters {
        let Some(at) = DateTime::from_timestamp(quarter as i64 * QUARTER_SECONDS, 0) else {
            continue;
        };
        let at = at.with_timezone(&zone);
        let day = at.weekday().num_days_from_monday() as usize;
        matrix[day][at.hour() as usize] += count;
    }
    let mut peak: Option<Peak> = None;
    for (day, hours) in matrix.iter().enumerate() {
        for (hour, count) in hours.iter().copied().enumerate() {
            if count > peak.as_ref().map_or(0, |peak| peak.count) {
                peak = Some(Peak { day, hour, count });
            }
        }
    }
    let heatmap = Heatmap {
        available: true,
        matrix,
        peak,
    };
    Ok((contributors, heatmap))
}

pub(super) async fn deletions(of: Reading<'_>, is_logged: bool) -> Result<Deletions, DbErr> {
    if !is_logged {
        return Ok(Deletions::default());
    }
    let gone = || recorded(of).filter(Column::DeletedAt.is_not_null());
    let (deleted, edited, top, recent) = tokio::try_join!(
        gone().count(of.db),
        recorded(of)
            .filter(Column::EditedAt.is_not_null())
            .count(of.db),
        gone()
            .select_only()
            .column(Column::AuthorId)
            .expr(Column::AuthorName.max())
            .expr_as(Func::count(Expr::col(Asterisk)), "total")
            .group_by(Column::AuthorId)
            .order_by_desc(Expr::col("total"))
            .limit(DELETERS_SHOWN)
            .into_tuple::<(String, Option<String>, i64)>()
            .all(of.db),
        gone()
            .order_by_desc(Column::DeletedAt)
            .limit(DELETED_SHOWN)
            .all(of.db),
    )?;
    Ok(Deletions {
        available: true,
        deleted,
        edited,
        top_deleted: top
            .into_iter()
            .map(|(user_id, user_tag, count)| Deleted {
                user_id,
                user_tag,
                count,
            })
            .collect(),
        recent_deleted: recent
            .into_iter()
            .map(|message| DeletedMessage {
                message_id: message.message_id,
                author_id: message.author_id,
                author_name: message.author_name,
                author_avatar: message.author_avatar,
                content: message.content,
                created_at: IsoDate(message.created_at),
                deleted_at: message.deleted_at.map(IsoDate),
                has_attachment: message.has_attachment,
            })
            .collect(),
    })
}
