//! `POST …/recruitment/candidatures`: an application a Google form sends, with the key of
//! the form instead of a session.
use runique::{
    axum::http::{HeaderMap, header},
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{
    auto_refusal::AutoRefusal,
    candidatures::ShownCandidature,
    checked_answers::{Answers, Candidate, refusal},
};
use base_database::db::{now, short_id};
use base_discord::{requests::messages::Embed, server_content::server};
use base_redis::shared_with_bot::forget_server_at_once;
use base_security::crypto::sha256_hex;
use base_settings::SETTINGS;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_questionnaires::recruitment_candidature::{self as candidature, CandidatureStatus};
use entities_team::{api_key, staff_member};
use guild_core::{
    language,
    network::data_server_of,
    staff_server::{self, Alert},
};
use member_notifications::{
    kinds::{APPLICATION_RECEIVED, Severity},
    sending::{Notice, Ways, send_to_each},
};

/// A key with one of these may send applications.
const ALLOWED: [&str; 4] = [
    "recruitment:submit",
    "recruitment:webhook",
    "recruitment:forms",
    "recruitment:manage",
];
/// The grades told of a new application.
const IN_CHARGE: [&str; 4] = ["Admin", "Administrateur", "Fondateur", "Direction"];
const HELPING: [&str; 2] = ["Manager", "Recrutement"];
const NAMELESS: &str = "Candidat Anonyme";
const BLUE: u32 = 0x58_65_F2;

#[derive(Deserialize)]
pub struct ServerInPath {
    guild_id: String,
}

fn key_in(headers: &HeaderMap) -> Option<&str> {
    let sent = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let bearer = || sent(header::AUTHORIZATION.as_str())?.strip_prefix("Bearer ");
    let key = sent("x-kotbo-api-key").or_else(|| sent("x-api-key"));
    let key = key.or_else(bearer).map(str::trim);
    key.filter(|key| !key.is_empty())
}

/// Refuses who has no key of this very server that lets them send applications.
async fn check_key(db: &ADb, headers: &HeaderMap, guild_id: &str) -> Result<(), Failure> {
    let refused = |why: &str| {
        tracing::warn!(guild_id, why, "candidature refusée : clé");
        let said = json!({ "error": t("api.unauthenticated"), "reason": why });
        Failure::Refused(StatusCode::UNAUTHORIZED, said)
    };
    let key = key_in(headers).ok_or_else(|| refused("missing_credentials"))?;
    let key = search!(api_key::Entity =>
        KeyHash eq sha256_hex(key), GuildId eq guild_id, IsActive eq true)
    .first(db)
    .await?
    .ok_or_else(|| refused("invalid_api_key"))?;
    let rights = key.permissions.as_deref().unwrap_or_default();
    if !rights.iter().any(|right| ALLOWED.contains(&right.as_str())) {
        return Err(refused("insufficient_permissions"));
    }
    api_key::ActiveModel {
        id: Set(key.id),
        last_used_at: Set(Some(now())),
        ..Default::default()
    }
    .update(db)
    .await?;
    Ok(())
}

/// The answers, which Google Forms may wrap once or twice in `data`.
fn answers_in(mut sent: Value) -> Answers {
    for _ in 0..2 {
        if sent["data"].is_object() {
            sent = sent["data"].take();
        }
    }
    match sent {
        Value::Object(answers) => answers,
        _ => Answers::new(),
    }
}

pub async fn receive(
    Extension(engine): Extension<AEngine>,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
    headers: HeaderMap,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_key(db, &headers, &guild_id).await?;
    let answers = answers_in(sent);
    let candidate = Candidate::read(&answers);
    let rules = AutoRefusal::of_server(db, &guild_id).await?;
    let lang = language::chosen(db, &guild_id).await;
    let refused = refusal(&answers, rules, lang);

    let status = if refused.is_some() {
        CandidatureStatus::AutoRejected
    } else {
        CandidatureStatus::Pending
    };
    let account = candidate.discord_id.as_ref();
    let username = candidate
        .username
        .unwrap_or_else(|| account.map_or_else(|| NAMELESS.to_string(), |id| format!("User_{id}")));
    let received = candidature::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_server_of(db, &guild_id, candidature::Entity).await),
        origin_guild_id: Set(Some(guild_id.clone())),
        discord_id: Set(candidate.discord_id),
        username: Set(Some(username)),
        email: Set(candidate.email),
        data: Set(Value::Object(answers)),
        status: Set(status),
        auto_rejected: Set(refused.is_some()),
        auto_reject_reason: Set(refused.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    forget_server_at_once(&engine, &guild_id).await;
    if refused.is_none() {
        // The application is kept: who couldn't be told changes nothing to it.
        if let Err(error) = tell_staff(db, &guild_id, &received).await {
            tracing::error!(%error, guild_id, "candidature reçue non annoncée");
        }
        announce(db, &guild_id, &received).await;
    }
    let answer = json!({
        "candidature": ShownCandidature::from(&received),
        "autoRejected": refused.is_some(),
        "autoRejectReason": refused.unwrap_or_default(),
    });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// Tells those of the staff who recruit.
async fn tell_staff(db: &ADb, guild_id: &str, received: &candidature::Model) -> Result<(), DbErr> {
    let grades: Vec<&str> = IN_CHARGE.into_iter().chain(HELPING).collect();
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let told: Vec<(String, String)> = search!(staff_member::Entity =>
        GuildId eq staff_data_id, Grade in (grades))
    .into_select()
    .select_only()
    .columns([staff_member::Column::UserId, staff_member::Column::Grade])
    .into_tuple()
    .all(db)
    .await?;
    let lang = language::chosen(db, guild_id).await;
    let name = received.username.as_deref().unwrap_or_default();
    let message = lang.get("bot.y2_rec_new_message").replace("{user}", name);
    let usual = lang.get("bot.y2_rec_new_title");
    let urgent = lang.get("bot.y2_rec_new_title_admin");
    for (is_in_charge, title, severity) in [
        (true, &urgent, Severity::Warning),
        (false, &usual, Severity::Info),
    ] {
        let group: Vec<&str> = told
            .iter()
            .filter(|(_, grade)| IN_CHARGE.contains(&grade.as_str()) == is_in_charge)
            .map(|(user_id, _)| user_id.as_str())
            .collect();
        let notice = Notice {
            guild_id,
            user_id: "",
            kind: &APPLICATION_RECEIVED,
            title,
            message: &message,
            severity,
            link: Some("/recruitment"),
            actor_id: None,
            data: Some(json!({ "candidatureId": received.id })),
        };
        let ways = || Ways {
            group_key: Some("recruitment.application_received"),
            ..Ways::default()
        };
        send_to_each(db, group, &notice, ways).await;
    }
    Ok(())
}

/// Tells the server of the staff, when it has a channel for that.
async fn announce(db: &ADb, guild_id: &str, received: &candidature::Model) {
    let lang = language::chosen(db, guild_id).await;
    let said = |key: &str| lang.get(&format!("bot.y2_rec_{key}")).into_owned();
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let server_name = server.map_or(guild_id, |server| server.name.as_str());
    let account = received.discord_id.as_ref();
    let account = account.map_or_else(|| said("not_provided"), |id| format!("<@{id}> ({id})"));
    let received_at = received.created_at.and_utc().timestamp();
    let address = format!("{}/recruitment", SETTINGS.dashboard_url);
    let name = received.username.clone();
    let foot = said("embed_footer").replace("{id}", &received.id);
    let embed = Embed {
        title: said("embed_title"),
        color: BLUE,
        fields: vec![
            (
                said("candidate"),
                name.unwrap_or_else(|| said("unknown")),
                true,
            ),
            ("Discord".to_string(), account, true),
            (said("received_at"), format!("<t:{received_at}:f>"), true),
            (
                said("file"),
                said("view_dashboard").replace("{url}", &address),
                false,
            ),
        ],
        footer: Some(foot.replace("{guild}", server_name)),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    staff_server::tell(db, guild_id, Alert::Recruitment, embed).await;
}
