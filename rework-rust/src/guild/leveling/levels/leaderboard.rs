//! `GET /leveling/leaderboard`: the members with the most experience, by
//! pages, among all of them or those a search is about.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{LEVELING, enter_to_read};
use base::{
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::people::identities,
};
use entities_progression::member_level::{Column, Entity};
use guild_core::{
    access::Own,
    leaderboards::{PAGE_SIZE, Page, places, searched, with_identity},
    network::data_server,
};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    search: String,
    page: Option<String>,
}

fn ranked(data_id: &str, user_ids: Option<&[String]>) -> Select<Entity> {
    let ranked = Entity::find().filter(Column::GuildId.eq(data_id));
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
    let data_id = data_server(db, guild_id).await;

    let searched = searched(db, &data_id, &asked.search).await?;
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
    let identities = identities::of_members(db, guild_id, &user_ids, PICTURE).await?;
    let names = identities::account_names(db, guild_id, &data_id, &user_ids).await?;
    let lines: Vec<Value> = rows
        .iter()
        .zip(ranks)
        .map(|(row, rank)| {
            let who = identities.get(&row.user_id);
            let mut line = with_identity(whole_row(row), who);
            if who.is_none() {
                line["displayName"] = json!(format!("Utilisateur {}", row.user_id));
            }
            line["username"] = json!(names.get(&row.user_id));
            line["rank"] = json!(rank);
            line
        })
        .collect();
    Ok(Json(json!({
        "rows": lines,
        "total": total,
        "page": page.number,
        "pageCount": page.count,
        "pageSize": PAGE_SIZE,
        "searchLimited": searched.is_some_and(|found| found.is_limited),
    }))
    .into_response())
}
