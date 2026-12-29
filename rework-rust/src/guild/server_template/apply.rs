//! `POST /server-template/apply` `{selection?, adopt?}`: makes what was picked in the
//! plan. What is already there, or shown to be by the staff (`adopt`), is taken as it is.
use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use crate::{
    check_admin, check_permissions, discord_server_not_found, known_ids,
    laying::{self, Asked, Laid},
    matches::{kind_of_id, pointed_out},
    plan::{self, Kind, completed, needed_permissions, usual_selection},
    reason_of, refused, turn,
};
use base_database::db::now;
use base_discord::server_content::server::{self, Server};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::{iso_date, strings_in};
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    journal,
    language::spoken_on,
    provisioning::{UnderWay, to_the_end},
    save,
    user::access::record,
};

pub async fn apply(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let answer = lay_out(&engine, &member, sent).await?;
    Ok(Json(answer).into_response())
}

/// Lays the server out with what is `sent`, and gives the answer of [`apply`].
pub async fn lay_out(engine: &AEngine, member: &InGuild, sent: Value) -> Result<Value, Failure> {
    check_admin(member)?;
    let (engine, member) = (AEngine::clone(engine), member.clone());
    to_the_end(async move { run(&engine, &member, &sent).await }).await
}

/// What the last setup left.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Before {
    server_template_applied_at: Option<NaiveDateTime>,
    server_template_applied_by: Option<String>,
    server_template_refs: Option<Value>,
}

async fn run(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Value, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let kept = server::read_again(guild_id).await?;
    let server = (*kept).as_ref().ok_or_else(discord_server_not_found)?;
    let under_way = UnderWay::start(&format!("server-template:{guild_id}"));
    let _under_way = under_way.ok_or_else(|| {
        let why = "api.server_template_under_way";
        refused(StatusCode::CONFLICT, why)
    })?;
    let _place = turn::wait().await.ok_or_else(|| {
        let why = "api.server_template_too_many";
        refused(StatusCode::TOO_MANY_REQUESTS, why)
    })?;

    let picked = sent["selection"].is_array();
    let selection = if picked {
        completed(strings_in(&sent["selection"]))
    } else {
        completed(usual_selection())
    };
    if selection.is_empty() {
        let why = "api.server_template_nothing_picked";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let lang = spoken_on(db, guild_id).await;
    let (taken, not_there) = pointed_out(&sent["adopt"], server, lang);
    if !not_there.is_empty() {
        let why = tf("api.server_template_not_there", &[not_there.join(", ")]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    if !picked {
        check_not_done(engine, server, &selection, &taken).await?;
    }
    check_permissions(guild_id, &needed_permissions(&selection)).await?;
    // Often the first thing done on a server: nothing may be saved of it yet.
    record(db, &[guild_id]).await?;

    let asked = Asked {
        guild_id: guild_id.to_string(),
        lang,
        reason: reason_of(member, lang),
        selection: selection.clone(),
        taken,
    };
    let laid = laying::lay_out(engine, asked).await;
    // One stopped half-way, or that made nothing, may be tried again at once.
    if laid.interrupted.is_none() && laid.items.iter().any(|item| item.created) {
        let kept = selection.into_iter().map(str::to_string).collect();
        let changes = guild::ActiveModel {
            server_template_applied_at: Set(Some(now())),
            server_template_applied_by: Set(Some(member.session.username.clone())),
            server_template_sections: Set(Some(kept)),
            ..Default::default()
        };
        save(db, guild_id, changes).await?;
    }
    let details = in_words(&laid);
    let action = "Mise en place du serveur";
    journal::note_by_hand(db, member, "Configuration", action, &details).await;
    answer_of(&laid)
}

/// Refuses to lay the usual plan out again over one already there: what is missing is
/// then picked by hand.
async fn check_not_done(
    engine: &AEngine,
    server: &Server,
    selection: &[&str],
    taken: &known_ids::KnownIds,
) -> Result<(), Failure> {
    let before: Option<Before> = guild::Entity::find_by_id(server.id())
        .into_partial_model()
        .one(&engine.db)
        .await?;
    let Some(before) = before else { return Ok(()) };
    let Some(at) = &before.server_template_applied_at else {
        return Ok(());
    };
    let mut known = known_ids::read(before.server_template_refs.as_ref());
    known.extend(taken.clone());
    let is_there = |key: &&str| {
        plan::find(key).is_none_or(|item| {
            let id = known.get(item.key);
            item.kind == Kind::Module || id.is_some_and(|id| is_on(server, item.kind, id))
        })
    };
    if selection.iter().all(is_there) {
        return Ok(());
    }
    let someone = || t("api.an_administrator").into_owned();
    let by = before.server_template_applied_by.unwrap_or_else(someone);
    let why = json!({
        "error": tf("api.server_template_already_done", &[by]),
        "appliedAt": iso_date(at),
    });
    Err(Failure::Refused(StatusCode::CONFLICT, why))
}

fn is_on(server: &Server, kind: Kind, id: &str) -> bool {
    if kind == Kind::Role {
        kind_of_id(server, id) == Some(Kind::Role)
    } else {
        server.channel(id).is_some()
    }
}

fn answer_of(laid: &Laid) -> Result<Value, Failure> {
    let mut answer = json!(laid);
    let Some(why) = &laid.interrupted else {
        answer["success"] = true.into();
        return Ok(answer);
    };
    answer["error"] = tf("api.server_template_interrupted", &[why]).into();
    Err(Failure::Refused(StatusCode::INTERNAL_SERVER_ERROR, answer))
}

/// For the journal.
fn in_words(laid: &Laid) -> String {
    let or_none = |names: Vec<&str>| match names.is_empty() {
        true => "aucun".to_string(),
        false => names.join(", "),
    };
    let named = |created: bool| {
        let items = laid.items.iter().filter(|item| item.created == created);
        or_none(items.map(|item| item.name.as_str()).collect())
    };
    let mut told = format!(
        "Créés : {}. Repris : {}. Modules activés : {}.",
        named(true),
        named(false),
        or_none(laid.modules.clone()),
    );
    if !laid.prepared_modules.is_empty() {
        let prepared = laid.prepared_modules.join(", ");
        told += &format!(" Préparés, en attente d'abonnement : {prepared}.");
    }
    if !laid.warnings.is_empty() {
        told += &format!(" Avertissements : {}", laid.warnings.join(" | "));
    }
    if let Some(why) = &laid.interrupted {
        told += &format!(" Interrompu : {why}");
    }
    told
}
