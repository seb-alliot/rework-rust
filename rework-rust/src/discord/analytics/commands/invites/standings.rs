//! `/invites leaderboard`: who brought the most members still there.
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::sea_query::{Expr, ExprTrait},
};

use base_discord::requests::messages::{Embed, Message};
use base_writing::format::created_at_of_id;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use entities_measures::member_invite::{Column, Entity};

const SHOWN: usize = 10;
/// An account younger than that on arrival may have been made for the ranking.
const YOUNG_DAYS: i64 = 7;
const UNKNOWN: &str = "Inconnu";

struct Inviter {
    tag: Option<String>,
    joined: i64,
    left: i64,
}

pub async fn leaderboard(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later().await?;
    let (db, lang) = (&call.engine.db, call.lang);
    let first = if call.boolean("sans_suspectes") == Some(true) {
        genuine(db, guild_id).await?
    } else {
        all(db, guild_id).await?
    };
    if first.is_empty() {
        let none = said(lang, "b5_invites_leaderboard_empty");
        return call.edit_answer(&Message::text(none)).await;
    }
    let lines: Vec<String> = first
        .iter()
        .enumerate()
        .map(|(at, inviter)| {
            let rank = match at {
                0 => "🥇".to_string(),
                1 => "🥈".to_string(),
                2 => "🥉".to_string(),
                at => format!("{}.", at + 1),
            };
            let stayed = (inviter.joined - inviter.left).to_string();
            let (joined, left) = (inviter.joined.to_string(), inviter.left.to_string());
            let values = [
                ("rank", rank.as_str()),
                ("tag", inviter.tag.as_deref().unwrap_or(UNKNOWN)),
                ("stayed", stayed.as_str()),
                ("joined", joined.as_str()),
                ("left", left.as_str()),
            ];
            said_with(lang, "b5_invites_leaderboard_line", &values)
        })
        .collect();
    let embed = Embed {
        title: said(lang, "b5_invites_leaderboard_title"),
        description: Some(said(lang, "b5_invites_leaderboard_intro")),
        color: PRIMARY,
        fields: vec![(said(lang, "b5_invites_top10"), lines.join("\n"), false)],
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// All the arrivals count.
async fn all(db: &ADb, guild_id: &str) -> Result<Vec<Inviter>, DbErr> {
    let stayed = || {
        let joined = Expr::col(Column::Id).count();
        joined.sub(Expr::col(Column::LeftAt).count())
    };
    let first = search!(Entity => GuildId eq guild_id, InviterId not_null)
        .into_select()
        .select_only()
        .column(Column::InviterId)
        .column_as(Expr::col(Column::Id).count(), "joined")
        .column_as(Expr::col(Column::LeftAt).count(), "gone")
        .group_by(Column::InviterId)
        .order_by_desc(stayed())
        .order_by_asc(Column::InviterId)
        .limit(SHOWN as u64)
        .into_tuple::<(String, i64, i64)>()
        .all(db)
        .await?;
    let ids: Vec<&str> = first.iter().map(|(id, _, _)| id.as_str()).collect();
    let mut tags = latest_tags(db, guild_id, &ids).await?;
    let first = first.into_iter().map(|(id, joined, left)| Inviter {
        tag: tags.remove(&id),
        joined,
        left,
    });
    Ok(first.collect())
}

/// The name each account had at its last invitation: it may have changed since the first.
async fn latest_tags(
    db: &ADb,
    guild_id: &str,
    inviter_ids: &[&str],
) -> Result<HashMap<String, String>, DbErr> {
    if inviter_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let tags = search!(Entity =>
        GuildId eq guild_id, InviterId in (inviter_ids), InviterTag not_null,
        asc InviterId, desc JoinedAt)
    .into_select()
    .select_only()
    .columns([Column::InviterId, Column::InviterTag])
    .distinct_on([Column::InviterId])
    .into_tuple::<(String, String)>()
    .all(db)
    .await?;
    Ok(tags.into_iter().collect())
}

/// Only who stayed counts, the first time they came, with an account old enough and not
/// theirs.
async fn genuine(db: &ADb, guild_id: &str) -> Result<Vec<Inviter>, DbErr> {
    type Join = (
        String,
        Option<String>,
        Option<String>,
        NaiveDateTime,
        Option<NaiveDateTime>,
    );

    let joins = search!(Entity => GuildId eq guild_id, asc JoinedAt)
        .into_select()
        .select_only()
        .columns([
            Column::UserId,
            Column::InviterId,
            Column::InviterTag,
            Column::JoinedAt,
            Column::LeftAt,
        ])
        .into_tuple::<Join>()
        .all(db)
        .await?;
    let mut known = HashSet::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut inviters: Vec<Inviter> = Vec::new();
    for (user_id, inviter_id, tag, joined_at, left_at) in joins {
        let is_old_enough = created_at_of_id(&user_id)
            .is_some_and(|created_at| joined_at - created_at >= TimeDelta::days(YOUNG_DAYS));
        let is_first = known.insert(user_id.clone());
        let Some(inviter_id) = inviter_id else {
            continue;
        };
        if !is_first || !is_old_enough || left_at.is_some() || inviter_id == user_id {
            continue;
        }
        let at = *places.entry(inviter_id).or_insert_with(|| {
            inviters.push(Inviter {
                tag: None,
                joined: 0,
                left: 0,
            });
            inviters.len() - 1
        });
        let inviter = &mut inviters[at];
        inviter.joined += 1;
        inviter.tag = tag.or(inviter.tag.take());
    }
    // The first to have brought somebody stays before those with as many.
    inviters.sort_by_key(|inviter| std::cmp::Reverse(inviter.joined));
    inviters.truncate(SHOWN);
    Ok(inviters)
}
