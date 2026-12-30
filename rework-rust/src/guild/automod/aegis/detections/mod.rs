//! What AegisAI noticed: read by the staff, then confirmed, called a false positive,
//! or its slow mode lifted.
mod alert_card;
mod decisions;
pub mod evidence;
pub mod sanctioned;
pub mod slow_mode;

use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::note;
use base_database::whole_row::whole_row;
use base_discord::server_content::server;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use entities_protection::aegis_detection::{self as detection, Model};
use guild_core::access::{InGuild, Own};
use guild_moderation::applied_sanctions::Person;

pub use decisions::Verdict;

const STATUSES: [&str; 4] = ["PENDING", "AUTO", "CONFIRMED", "DISMISSED"];
const KINDS: [&str; 4] = ["TOXIC", "HARASSMENT", "CONFLICT", "DISTRESS"];
const BY_PAGE: usize = 30;
const PICTURE: u16 = 64;

/// What is asked: a word not known asks for all.
#[derive(Default, Deserialize)]
pub struct Wanted {
    pub status: Option<String>,
    pub kind: Option<String>,
    /// Those noticed before this moment.
    pub before: Option<String>,
}

/// `GET /aegis/detections`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(wanted): Query<Wanted>,
) -> Result<Response, Failure> {
    Ok(Json(listed(&engine.db, &member, &wanted).await?).into_response())
}

/// `{ detections, hasMore }`, the latest first. What was written is for the staff who
/// decides alone.
pub async fn listed(db: &ADb, member: &InGuild, wanted: &Wanted) -> Result<Value, Failure> {
    let guild_id = member.guild_id.as_str();
    let mut asked = search!(detection::Entity => GuildId eq guild_id, desc CreatedAt);
    let known = |value: &Option<String>, all: &[&str]| {
        value.clone().filter(|value| all.contains(&value.as_str()))
    };
    if let Some(status) = known(&wanted.status, &STATUSES) {
        asked = asked.filter(detection::Column::Status.eq(status));
    }
    if let Some(kind) = known(&wanted.kind, &KINDS) {
        asked = asked.filter(detection::Column::Kind.eq(kind));
    }
    if let Some(before) = wanted.before.as_deref().and_then(date_in) {
        asked = asked.filter(detection::Column::CreatedAt.lt(before));
    }
    let mut found = asked.limit(BY_PAGE as u64 + 1).all(db).await?;
    let has_more = found.len() > BY_PAGE;
    found.truncate(BY_PAGE);

    let named = found.iter().flat_map(|one| {
        let target = one.target_user_id.as_deref();
        [Some(one.author_id.as_str()), target].into_iter().flatten()
    });
    let named = identities::once_each(named);
    let (members, server) = tokio::join!(
        identities::of_members(db, guild_id, &named, PICTURE),
        server::server(guild_id),
    );
    let members = members?;
    // Without Discord, the channels show their identifier only.
    let server = server.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let shows_words = member.access.can_moderate();
    let shown = found.iter().map(|one| {
        let author = members.get(&one.author_id);
        let target = one.target_user_id.as_ref().and_then(|id| members.get(id));
        let channel = server.and_then(|server| server.channel(&one.channel_id));
        let mut shown = whole_row(one);
        if !shows_words {
            shown["excerpt"] = Value::Null;
        }
        shown["authorName"] = json!(author.map(|author| &author.name));
        shown["authorAvatar"] = json!(author.and_then(|author| author.avatar_url.as_ref()));
        shown["targetName"] = json!(target.map(|target| &target.name));
        shown["channelName"] = json!(channel.map(|channel| &channel.name));
        shown
    });
    let shown: Vec<Value> = shown.collect();
    Ok(json!({ "detections": shown, "hasMore": has_more }))
}

/// `POST /aegis/detections/{detection_id}/{verdict}`: `confirm`, `dismiss` or `unslow`.
pub async fn send_verdict(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, detection_id, verdict)): Path<(String, String, String)>,
) -> Result<Response, Failure> {
    let Some(verdict) = Verdict::named(&verdict) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let decided = decide(&engine, &member, &detection_id, verdict).await?;
    Ok(Json(json!({ "detection": whole_row(&decided) })).into_response())
}

/// Decides the detection `id` for `member`: for the staff who moderates.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    verdict: Verdict,
) -> Result<Model, Failure> {
    if !member.access.can_moderate() {
        let why = t("api.aegis_decision_reserved");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if (*server::server(&member.guild_id).await?).is_none() {
        let why = t("api.discord_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let actor = Person::from(member);
    let decided = verdict
        .take(&engine.db, &member.guild_id, actor, id)
        .await?;
    let told = match verdict {
        Verdict::Confirm => "confirmée",
        Verdict::Dismiss => "faux positif",
        Verdict::Unslow => "mode lent levé",
    };
    note(engine, member, &format!("Détection {id} : {told}.")).await;
    Ok(decided)
}
