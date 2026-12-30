//! `GET /leveling/leaderboard`: the members with the most experience, by
//! pages, among all of them or those a search is about.
use std::borrow::Cow;

use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::tf};

use crate::{LEVELING, enter_to_read};
use base_database::whole_row::whole_row;
use base_discord_people::identities;
use base_web::response::Failure;
use entities_progression::member_level::{Column, Entity};
use guild_core::{
    access::Own,
    leaderboards::{PAGE_SIZE, Page, places, searched},
    network::{data_server, data_server_of},
};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    search: String,
    page: Option<String>,
}

/// The levels of a member, with who they are.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLevel<'a> {
    #[serde(flatten)]
    pub row: Value,
    pub display_name: Cow<'a, str>,
    pub avatar_url: Option<&'a str>,
    pub username: Option<&'a str>,
    pub rank: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardAnswer<'a> {
    pub rows: Vec<ShownLevel<'a>>,
    pub total: u64,
    pub page: u64,
    pub page_count: u64,
    pub page_size: u64,
    pub search_limited: bool,
}

fn ranked(data_id: &str, user_ids: Option<&[String]>) -> Select<Entity> {
    let ranked = search!(Entity => GuildId eq data_id).into_select();
    match user_ids {
        Some(user_ids) => ranked.filter(Column::UserId.is_in(user_ids.iter().map(String::as_str))),
        None => ranked,
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, LEVELING).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, Entity).await;
    let member_data_id = data_server(db, guild_id).await;
    let searched = searched(db, &member_data_id, &asked.search).await?;
    let among = searched.as_ref().map(|found| found.user_ids.as_slice());
    let total = ranked(&data_id, among).count(db).await?;
    let page = Page::of(asked.page.as_deref(), total);
    // The identifier settles the ties: two pages never show the same line.
    let rows = ranked(&data_id, among)
        .order_by_desc(Column::Xp)
        .order_by_asc(Column::UserId)
        .offset(page.skipped())
        .limit(PAGE_SIZE)
        .all(db)
        .await?;
    // A search doesn't change where a member stands on the server.
    let ranks: Vec<i64> = if searched.is_some() {
        let scores: Vec<i32> = rows.iter().map(|row| row.xp).collect();
        let places = places(db, ranked(&data_id, None), Column::Xp, &scores).await?;
        scores
            .iter()
            .map(|score| places.get(score).copied().unwrap_or(1))
            .collect()
    } else {
        (page.skipped() as i64 + 1..).take(rows.len()).collect()
    };

    let user_ids: Vec<&str> = rows.iter().map(|row| row.user_id.as_str()).collect();
    let (identities, names) = tokio::try_join!(
        identities::of_members(db, guild_id, &user_ids, PICTURE),
        identities::account_names(db, guild_id, &member_data_id, &user_ids),
    )?;
    let lines = rows
        .iter()
        .zip(ranks)
        .map(|(row, rank)| {
            let who = identities.get(&row.user_id);
            let picture = who.and_then(|who| who.avatar_url.as_deref());
            ShownLevel {
                row: whole_row(row),
                display_name: who.map_or_else(
                    || tf("api.unnamed_user", &[&row.user_id]).into(),
                    |who| who.name.as_str().into(),
                ),
                avatar_url: picture.filter(|url| !url.is_empty()),
                username: names.get(&row.user_id).map(String::as_str),
                rank,
            }
        })
        .collect();
    Ok(Json(LeaderboardAnswer {
        rows: lines,
        total,
        page: page.number,
        page_count: page.count,
        page_size: PAGE_SIZE,
        search_limited: searched.is_some_and(|found| found.is_limited),
    })
    .into_response())
}
