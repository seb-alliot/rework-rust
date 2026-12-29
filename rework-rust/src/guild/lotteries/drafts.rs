//! `POST /lotteries` and `PUT /lotteries/{lottery_id}`: the lotteries nobody
//! reads yet, whose every setting still changes.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::{ActiveValue::Unchanged, Condition};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    LOTTERY, LotteryInPath, admins_only, conflict, look, note, open_changes, refused_with,
    stored::{self, Prize, Terms},
};
use crate::formulaires::{LotteryDetails, OFFERS, PRIZES};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::whole_row::whole_row;
use base_discord::{rights::bot_rights, server_content::server};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::{iso_date, merged};
use entities_games::{
    lottery::{ActiveModel, Entity, Model},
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

pub(super) fn bad_request(code: &str, why: &str) -> Failure {
    refused_with(StatusCode::BAD_REQUEST, code, why)
}

/// A setting of the wrong form, told by the name the bot gives it.
pub(super) fn invalid(code: &str) -> Failure {
    let name = code.trim_start_matches("lot_").to_uppercase();
    bad_request(code, &format!("Loterie invalide ({name})."))
}

/// A lottery sent, with the items and the roles it names.
struct Draft<'a> {
    lottery: ActiveModel,
    item_ids: HashSet<&'a str>,
    role_ids: HashSet<&'a str>,
}

/// The lottery `sent` describes, in the order the page shows its mistakes.
fn read(sent: &Value) -> Result<Draft<'_>, stored::Wrong> {
    static NOTHING: Value = Value::Array(Vec::new());
    let details = LotteryDetails::read(sent)?;
    let listed = |name: &str| {
        let sent = sent.get(name).filter(|sent| !sent.is_null());
        sent.unwrap_or(&NOTHING)
    };
    let offers = stored::checked_offers(listed(OFFERS))?;
    let prizes = stored::checked_prizes(listed(PRIZES))?;
    let sent_look = sent.get("appearance").unwrap_or(&Value::Null);
    let appearance = look::checked_appearance(sent_look)?;
    let offered = offers.iter().filter_map(|offer| match offer.terms {
        Terms::Item { item_id, .. } => Some(item_id),
        _ => None,
    });
    let given = prizes.iter().filter_map(|prize| match prize {
        Prize::Item { item_id, .. } => Some(*item_id),
        _ => None,
    });
    let roles = prizes.iter().filter_map(|prize| match prize {
        Prize::Role { role_id } => Some(*role_id),
        _ => None,
    });
    Ok(Draft {
        item_ids: offered.chain(given).collect(),
        role_ids: roles.collect(),
        lottery: ActiveModel {
            offers: Set(json!(offers)),
            prizes: Set(json!(prizes)),
            appearance: Set(json!(appearance)),
            ..details
        },
    })
}

/// Refuses a channel or an item the server doesn't have, and a role the bot
/// can't give.
async fn check(db: &ADb, guild_id: &str, data_id: &str, draft: &Draft<'_>) -> Result<(), Failure> {
    let Draft {
        lottery,
        item_ids,
        role_ids,
    } = draft;
    let channels: Vec<&str> = [&lottery.channel_id, &lottery.request_channel_id]
        .into_iter()
        .filter_map(|channel| channel.try_as_ref()?.as_deref())
        .collect();

    let known = async {
        if channels.is_empty() && role_ids.is_empty() {
            return None;
        }
        server::server(guild_id).await.ok()
    };
    let rights = async {
        if role_ids.is_empty() {
            return None;
        }
        bot_rights::on_server(guild_id).await
    };
    let wanted = item_ids.len() as u64;
    let found = async {
        if item_ids.is_empty() {
            return Ok(0);
        }
        let of_server = Condition::any()
            .add(item::Column::GuildId.is_null())
            .add(item::Column::GuildId.eq(data_id));
        item::Entity::find()
            .filter(item::Column::Id.is_in(item_ids.iter().copied()))
            .filter(of_server)
            .count(db)
            .await
    };
    let (known, rights, found) = tokio::join!(known, rights, found);
    let known = known.as_deref().and_then(Option::as_ref);
    let has_channel = |id: &&str| {
        known.is_some_and(|known| known.channels.iter().any(|channel| channel.id == **id))
    };
    if !channels.iter().all(has_channel) {
        return Err(bad_request("lot_bad_channel", "Salon invalide."));
    }

    if found? < wanted {
        let why = "Un objet choisi n'existe pas sur ce serveur.";
        return Err(bad_request("lot_unknown_item", why));
    }
    if !role_ids.is_empty() {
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

/// Writes the line of the journal, and shows the change on the pages open.
pub(super) async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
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
    let draft = read(&body).map_err(invalid)?;
    let data_id = data_server(db, &member.guild_id).await;
    check(db, &member.guild_id, &data_id, &draft).await?;
    let lottery = ActiveModel {
        guild_id: Set(data_id),
        created_by: Set(Some(member.session.user_id.clone())),
        ..draft.lottery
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
pub(super) async fn find_lottery(
    db: &ADb,
    member: &InGuild,
    id: &str,
) -> Result<(String, Model), Failure> {
    enter(db, member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let before = search!(Entity => Id eq id, GuildId eq data_id.as_str())
        .first(db)
        .await?;
    Ok((data_id, before.ok_or_else(unknown_lottery)?))
}

fn unknown_lottery() -> Failure {
    let (status, why) = (StatusCode::NOT_FOUND, "Loterie introuvable.");
    refused_with(status, "lot_not_found", why)
}

/// Changes a draft: what `body` leaves out stays.
async fn change_draft(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    before: &Model,
    body: Value,
) -> Result<(), Failure> {
    let sent = sent_over_saved(before, body);
    let draft = read(&sent).map_err(invalid)?;
    check(db, guild_id, data_id, &draft).await?;
    let lottery = ActiveModel {
        id: Unchanged(before.id.clone()),
        ..draft.lottery
    };
    lottery.update(db).await?;
    Ok(())
}

/// `PUT /lotteries/{lottery_id}`: what an open lottery still changes is in
/// [`open_changes`].
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (data_id, before) = find_lottery(db, &member, &lottery_id).await?;
    match before.status.as_str() {
        "DRAFT" => change_draft(db, &member.guild_id, &data_id, &before, body).await?,
        "OPEN" => open_changes::save(&engine, &member.guild_id, &before, &body).await?,
        _ => return Err(conflict("lot_not_editable")),
    }

    let details = format!("« {} » ({})", before.title, before.status);
    record_write(&engine, &member, "Modification d'une loterie", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
