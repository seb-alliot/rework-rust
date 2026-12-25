//! `POST /lotteries` and `PUT /lotteries/{lottery_id}`: the lotteries nobody
//! reads yet, whose every setting still changes.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition};

use super::{LOTTERY, LotteryInPath, admins_only, note, refused, refused_with, stored};
use crate::formulaires::{LotteryDetails, OFFERS, PRIZES};
use base::{
    bot::{
        relay::forward_to_bot,
        told::live_updates::{self, tell_pages},
    },
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::whole_row::whole_row,
        web::{
            request::{JsonBody, json_and_request},
            response::Failure,
        },
        writing::format::{iso_date, merged},
    },
    discord::{rights::bot_rights, server_content::server},
};
use entities_games::{
    lottery::{ActiveModel, Column, Entity, Model},
    rpg_item as item,
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
    network::data_server,
};

async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, LOTTERY).await?.rights(LOTTERY);
    if member.access.can_manage_settings() || rights.can_configure {
        Ok(())
    } else {
        Err(admins_only())
    }
}

fn bad_request(code: &str, why: &str) -> Failure {
    refused_with(StatusCode::BAD_REQUEST, code, why)
}

/// A setting of the wrong form, told by the name the bot gives it.
fn invalid(code: &str) -> Failure {
    let name = code.trim_start_matches("lot_").to_uppercase();
    bad_request(code, &format!("Loterie invalide ({name})."))
}

/// The lottery `sent` describes, in the order the page shows its mistakes.
fn read(sent: &Value) -> Result<ActiveModel, stored::Wrong> {
    let details = LotteryDetails::read(sent)?;
    let listed = |name: &str| {
        let sent = sent.get(name).filter(|sent| !sent.is_null());
        sent.cloned().unwrap_or_else(|| json!([]))
    };
    let offers = stored::checked_offers(&listed(OFFERS))?;
    let prizes = stored::checked_prizes(&listed(PRIZES))?;
    let look = sent.get("appearance").unwrap_or(&Value::Null);
    let appearance = stored::checked_appearance(look)?;
    Ok(ActiveModel {
        offers: Set(json!(offers)),
        prizes: Set(json!(prizes)),
        appearance: Set(appearance),
        ..details
    })
}

/// The identifiers under `name` in the lines of the kind `kind`.
fn named<'a>(lists: &[&'a Value], kind: &str, name: &str) -> HashSet<&'a str> {
    let mut named = HashSet::new();
    for list in lists {
        for line in list.as_array().into_iter().flatten() {
            if line["kind"] == kind {
                named.extend(line.get(name).and_then(Value::as_str));
            }
        }
    }
    named
}

/// Refuses a channel or an item the server doesn't have, and a role the bot
/// can't give.
async fn check(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    lottery: &ActiveModel,
) -> Result<(), Failure> {
    let nothing = Value::Null;
    let offers = lottery.offers.try_as_ref().unwrap_or(&nothing);
    let prizes = lottery.prizes.try_as_ref().unwrap_or(&nothing);
    let channels: Vec<&str> = [&lottery.channel_id, &lottery.request_channel_id]
        .into_iter()
        .filter_map(|channel| channel.try_as_ref()?.as_deref())
        .collect();
    let role_ids = named(&[prizes], "ROLE", "roleId");

    let known = if channels.is_empty() && role_ids.is_empty() {
        None
    } else {
        server::server(guild_id).await.ok()
    };
    let known = known.as_deref().and_then(Option::as_ref);
    let has_channel = |id: &&str| {
        known.is_some_and(|known| known.channels.iter().any(|channel| channel.id == **id))
    };
    if !channels.iter().all(has_channel) {
        return Err(bad_request("lot_bad_channel", "Salon invalide."));
    }

    let item_ids: Vec<&str> = named(&[offers, prizes], "ITEM", "itemId")
        .into_iter()
        .collect();
    if !item_ids.is_empty() {
        let wanted = item_ids.len() as u64;
        let of_server = Condition::any()
            .add(item::Column::GuildId.is_null())
            .add(item::Column::GuildId.eq(data_id));
        let found = item::Entity::find()
            .filter(item::Column::Id.is_in(item_ids))
            .filter(of_server)
            .count(db)
            .await?;
        if found < wanted {
            let why = "Un objet choisi n'existe pas sur ce serveur.";
            return Err(bad_request("lot_unknown_item", why));
        }
    }

    if !role_ids.is_empty() {
        let rights = bot_rights::on_server(guild_id).await;
        let can_give = |id: &&str| {
            let role = known.and_then(|known| known.roles.iter().find(|role| role.id == **id));
            role.zip(rights.as_ref())
                .is_some_and(|(role, rights)| rights.is_over(role))
        };
        if !role_ids.iter().all(can_give) {
            let why = "Le bot ne peut pas donner un des rôles choisis.";
            return Err(bad_request("lot_bad_role", why));
        }
    }
    Ok(())
}

async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    note(&engine.db, member, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::LOTTERIES);
}

/// `POST /lotteries`: a new draft.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let lottery = read(&body).map_err(invalid)?;
    let data_id = data_server(db, &member.guild_id).await;
    check(db, &member.guild_id, &data_id, &lottery).await?;
    let lottery = ActiveModel {
        guild_id: Set(data_id),
        created_by: Set(Some(member.session.user_id.clone())),
        ..lottery
    };
    let saved = lottery.insert(db).await?;

    let details = format!(
        "« {} » (brouillon), tirage le {}",
        saved.title,
        iso_date(&saved.ends_at)
    );
    record_write(&engine, &member, "Création d'une loterie", &details).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": saved.id }))).into_response())
}

/// What the page sends over `before`: it may send a part of the form only.
/// `null` empties the limit of tickets, the look and the channels; anywhere
/// else it is a field left out.
fn sent_over_saved(before: &Model, mut body: Value) -> Value {
    const EMPTIED: [&str; 4] = ["maxTickets", "appearance", "channelId", "requestChannelId"];
    if let Some(sent) = body.as_object_mut() {
        sent.retain(|name, sent| match name.as_str() {
            "wheelAnimation" => sent.is_boolean(),
            name => !sent.is_null() || EMPTIED.contains(&name),
        });
    }
    merged([whole_row(before), body])
}

/// The lottery `id`, for a member who may change it, with the server its data is
/// kept under.
async fn find_lottery(db: &ADb, member: &InGuild, id: &str) -> Result<(String, Model), Failure> {
    enter(db, member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let before = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let Some(before) = before else {
        let (status, why) = (StatusCode::NOT_FOUND, "Loterie introuvable.");
        return Err(refused_with(status, "lot_not_found", why));
    };
    Ok((data_id, before))
}

/// Whether the bot has to change the lottery `id` itself: its announcement on
/// Discord follows.
pub async fn is_open(db: &ADb, member: &InGuild, id: &str) -> Result<bool, Failure> {
    Ok(find_lottery(db, member, id).await?.1.status == "OPEN")
}

/// Changes a draft: what `body` leaves out stays.
pub async fn change_draft(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    body: Value,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (data_id, before) = find_lottery(db, member, id).await?;
    if before.status != "DRAFT" {
        let why = "Cette loterie ne peut plus être modifiée.";
        return Err(refused("lot_not_editable", why));
    }

    let lottery = read(&sent_over_saved(&before, body)).map_err(invalid)?;
    check(db, &member.guild_id, &data_id, &lottery).await?;
    let lottery = ActiveModel {
        id: Unchanged(id.to_string()),
        ..lottery
    };
    lottery.update(db).await?;

    let details = format!("« {} » ({})", before.title, before.status);
    record_write(engine, member, "Modification d'une loterie", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `PUT /lotteries/{lottery_id}`: an open lottery is the bot's.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    if is_open(&engine.db, &member, &lottery_id).await? {
        return Ok(forward_to_bot(request).await);
    }
    let (body, _) = match json_and_request(request).await {
        Ok(read) => read,
        Err(refusal) => return Ok(refusal),
    };
    change_draft(&engine, &member, &lottery_id, body).await
}
