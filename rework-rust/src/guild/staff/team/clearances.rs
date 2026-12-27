//! `/staff/{staff_user_id}/clearances`: how far a member of the staff is
//! trusted, in general and in each pole.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{http::request::Request as Page, prelude::*};
use sea_orm::TransactionTrait;

use crate::{account_in, enter, formulaires::MemberClearances, record_write, refused};
use base_web::{request::JsonBody, response::Failure};
use entities_team::{staff_clearance_level as level, staff_hierarchy as pole, staff_member};
use form_shared::sent_columns::checked;
use guild_core::{access::InGuild, network::data_server};

#[derive(Deserialize)]
pub struct AccountInPath {
    staff_user_id: String,
}

/// `PATCH /staff/{staff_user_id}/clearances`: `{ generalClearanceId?,
/// poleClearances? }`. A level or a pole the server doesn't have is left out.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(AccountInPath { staff_user_id }): Path<AccountInPath>,
    JsonBody(mut sent): JsonBody,
) -> Result<Response, Failure> {
    let user_id = account_in(&staff_user_id)?;
    enter(&engine.db, &member).await?;
    let general = sent.get("generalClearanceId");
    let asked = Asked {
        general: general.map(|general| general.as_str().map(str::to_string)),
        by_pole: sent.get_mut("poleClearances").map(Value::take),
    };
    save_clearances(&engine, &member, user_id, asked).await
}

/// The same from the form of the page.
pub async fn change_sent(
    engine: &AEngine,
    member: &InGuild,
    staff_user_id: &str,
    mut sent: MemberClearances,
    request: &Page,
) -> Result<Response, Failure> {
    let user_id = account_in(staff_user_id)?;
    enter(&engine.db, member).await?;
    let fields = request.prisme.checked_data();
    let shows_general = fields.is_some_and(|sent| sent.contains_key(MemberClearances::GENERAL));
    if let Some(fields) = fields {
        sent.with_poles(fields);
    }
    let form = checked(sent, request).await?;
    let asked = Asked {
        general: shows_general.then(|| form.general()),
        by_pole: Some(form.by_pole()),
    };
    save_clearances(engine, member, user_id, asked).await
}

/// The levels asked for a member. What is left out stays as it is.
struct Asked {
    general: Option<Option<String>>,
    /// A level by pole.
    by_pole: Option<Value>,
}

async fn save_clearances(
    engine: &AEngine,
    member: &InGuild,
    user_id: &str,
    asked: Asked,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;

    // Held: a level removed meanwhile would be written back.
    let transaction = db.begin().await?;
    let Some((line, general_kept, by_pole_kept)) = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::GeneralClearanceId,
            staff_member::Column::PoleClearances,
        ])
        .filter(staff_member::Column::GuildId.eq(data_id.as_str()))
        .filter(staff_member::Column::UserId.eq(user_id))
        .lock_exclusive()
        .into_tuple::<(String, Option<String>, Value)>()
        .one(&transaction)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.staff_member_not_found"));
    };
    let levels = level::Entity::find()
        .select_only()
        .columns([level::Column::Id, level::Column::Name])
        .filter(level::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(String, String)>()
        .all(&transaction)
        .await?;
    let poles = pole::Entity::find()
        .select_only()
        .column(pole::Column::Id)
        .filter(pole::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<String>()
        .all(&transaction)
        .await?;
    let levels: HashMap<String, String> = levels.into_iter().collect();
    let poles: HashSet<String> = poles.into_iter().collect();
    let level = |id: &str| levels.get_key_value(id);

    let general = match &asked.general {
        Some(asked) => asked.as_deref(),
        None => general_kept.as_deref(),
    }
    .and_then(level);
    let by_pole = asked.by_pole.as_ref().unwrap_or(&by_pole_kept);
    let by_pole: Map<String, Value> = by_pole
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(pole, given)| {
            poles.contains(*pole) && given.as_str().is_some_and(|id| levels.contains_key(id))
        })
        .map(|(pole, given)| (pole.clone(), given.clone()))
        .collect();

    let changed = staff_member::ActiveModel {
        id: Set(line),
        general_clearance_id: Set(general.map(|(id, _)| id.clone())),
        pole_clearances: Set(Value::Object(by_pole)),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    transaction.commit().await?;

    let name = general.map_or("aucun", |(_, name)| name.as_str());
    let details = format!("Membre {user_id} · Général {name}");
    let action = "Mise à jour habilitations staff";
    record_write(engine, member, action, &details).await;
    Ok(Json(json!({ "member": {
        "id": changed.id,
        "userId": changed.user_id,
        "generalClearanceId": changed.general_clearance_id,
        "poleClearances": changed.pole_clearances,
    } }))
    .into_response())
}
