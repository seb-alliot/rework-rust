//! `POST /raid-protection/vision/reviews/{review_id}`: whether an image close to one the
//! server refuses is one of them. Its author is then treated as if it had been known.
// Bot: visionService.ts, `decideVisionReview`.
use runique::chrono::TimeDelta;
use runique::sea_orm::TransactionTrait;
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    translation::{Lang, current_lang, t, with_lang},
};
use sea_query::OnConflict;

use super::BLOCKED;
use crate::{Doing, enter, settings};
use base_bot::told::after_write::{VISION_REVIEW, tell_bot_about};
use base_database::db::now;
use base_discord::{
    requests::messages::remove,
    server_content::{
        channels,
        server::{self, User},
    },
};
use base_web::{request::JsonBody, response::Failure};
use entities_protection::{scam_image_hash as image, vision_list as list, vision_review as review};
use entities_sanctions::sanction;
use guild_core::{
    access::{InGuild, Own},
    journal, language,
    network::{data_server, data_server_of},
};
use guild_moderation::{
    applied_sanctions::{
        Person, Source,
        by_filter::{Chosen, give},
    },
    bot_texts::said,
};

const ACTIONS: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];
/// Several images of a member judged in a row cost one sanction.
const BETWEEN_SANCTIONS: TimeDelta = TimeDelta::minutes(1);

#[derive(Deserialize)]
pub struct ReviewInPath {
    review_id: String,
}

#[derive(Serialize)]
pub struct Decision {
    ok: bool,
    status: &'static str,
    /// What its author got.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sanction: Option<String>,
}

/// `{ decision: "confirm" | "dismiss" }`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ReviewInPath { review_id }): Path<ReviewInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_refused = sent["decision"] == "confirm";
    let decided = decide(&engine, &member, &review_id, is_refused).await?;
    Ok(Json(decided).into_response())
}

/// Decides a review once: of two decisions sent together, the second is refused.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    review_id: &str,
    is_refused: bool,
) -> Result<Decision, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let known = search!(review::Entity => Id eq review_id, GuildId eq data_id.as_str())
        .count(db)
        .await?;
    if known == 0 {
        let why = t("api.vision_review_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let lang = language::spoken_on(db, guild_id).await;

    let changes = db.begin().await?;
    let status = if is_refused { "CONFIRMED" } else { "DISMISSED" };
    let user_id = member.session.user_id.as_str();
    let claimed = review::Entity::update_many()
        .set(review::ActiveModel {
            status: Set(status.to_string()),
            handled_by: Set(Some(user_id.to_string())),
            handled_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(review::Column::Id.eq(review_id))
        .filter(review::Column::Status.eq("PENDING"))
        .exec_with_returning(&changes)
        .await?;
    let Some(judged) = claimed.into_iter().next() else {
        let why = said(lang, "x9_vision_err_already_handled", &[]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    keep_image(&changes, &judged, is_refused, user_id).await?;
    changes.commit().await?;

    let shared = is_refused && judged.list_id.is_none();
    let about = json!({
        "confirmedHash": shared.then_some(&judged.sha256),
        "fingerprint": shared.then_some(&judged.fingerprint),
    });
    tell_bot_about(guild_id, VISION_REVIEW, about);

    let sanction = if is_refused {
        // To the end, even when the page is closed meanwhile.
        let work = punish(db.clone(), guild_id.to_string(), judged, lang);
        let given = tokio::spawn(with_lang(current_lang(), work)).await;
        given.unwrap_or_else(|error| {
            tracing::error!(%error, "sanction d'une image refusée interrompue");
            None
        })
    } else {
        None
    };
    let action = if is_refused {
        "Image Kotbo Vision confirmée"
    } else {
        "Image Kotbo Vision écartée"
    };
    journal::note_by_hand(db, member, "Kotbo Vision", action, review_id).await;
    Ok(Decision {
        ok: true,
        status,
        sanction,
    })
}

/// Writes the image in the catalogue: refused from now on, or never pointed at again.
async fn keep_image(
    changes: &impl ConnectionTrait,
    judged: &review::Model,
    is_refused: bool,
    user_id: &str,
) -> Result<(), DbErr> {
    let parent = match judged.match_id.as_deref() {
        Some(id) => {
            let parent = image::Entity::find_by_id(id).select_only();
            let parent = parent.column(image::Column::Id);
            parent.into_tuple::<String>().one(changes).await?
        }
        None => None,
    };
    let kept = image::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(Some(judged.guild_id.clone())),
        list_id: Set(judged.list_id.clone()),
        parent_id: Set(parent),
        hash: Set(judged.sha256.clone()),
        fingerprint: Set(Some(judged.fingerprint.clone())),
        thumb: Set(judged.thumb.clone()),
        source: Set(if is_refused { "REVIEW" } else { "DISMISSED" }.to_string()),
        status: Set(if is_refused { BLOCKED } else { "ALLOWED" }.to_string()),
        added_by: Set(Some(user_id.to_string())),
        created_at: Set(now()),
        ..Default::default()
    };
    let is_known = OnConflict::columns([image::Column::GuildId, image::Column::Hash])
        .update_columns([image::Column::Status, image::Column::ListId])
        .to_owned();
    image::Entity::insert(kept)
        .on_conflict(is_known)
        .exec_without_returning(changes)
        .await?;
    Ok(())
}

/// Removes the message left waiting and sanctions its author; tells what they got.
async fn punish(db: ADb, guild_id: String, judged: review::Model, lang: Lang) -> Option<String> {
    let given = try_punish(&db, &guild_id, &judged, lang).await;
    given.unwrap_or_else(|why| {
        let user_id = &judged.author_id;
        tracing::warn!(
            ?why,
            guild_id,
            user_id,
            "auteur d'une image refusée non sanctionné"
        );
        None
    })
}

async fn try_punish(
    db: &ADb,
    guild_id: &str,
    judged: &review::Model,
    lang: Lang,
) -> Result<Option<String>, Failure> {
    let channel_id = judged.channel_id.as_str();
    if let Some(message_id) = judged.message_id.as_deref()
        && channels::is_of_server(channel_id, guild_id).await?
        && let Err(error) = remove(channel_id, message_id, "").await
    {
        tracing::warn!(%error, message_id, "message d'une image refusée non supprimé");
    }
    let settings = settings::of_server(db, guild_id).await?;
    let list = match judged.list_id.as_deref() {
        Some(id) => {
            search!(list::Entity => Id eq id, GuildId eq judged.guild_id.as_str())
                .first(db)
                .await?
        }
        None => None,
    };
    // A list without a sanction of its own takes the usual one.
    let own = list.as_ref();
    let own = own.and_then(|list| Some((list.sanction.as_deref()?, list.duration_min)));
    let own = own.filter(|(action, _)| !action.is_empty());
    let usual = (
        settings.vision_sanction.as_str(),
        settings.vision_duration_min,
    );
    let (action, duration_min) = own.unwrap_or(usual);
    let action = Some(action).filter(|action| ACTIONS.contains(action));
    let action = action.unwrap_or("TIMEOUT");
    let duration_min = duration_min.filter(|minutes| *minutes > 0);
    if action == "DELETE" {
        return Ok(Some(label("DELETE", duration_min)));
    }

    let author_id = judged.author_id.as_str();
    if was_just_sanctioned(db, guild_id, judged).await? {
        return Ok(None);
    }
    let (account, author) = tokio::try_join!(
        server::ask_user(author_id),
        server::ask_member(guild_id, author_id),
    )?;
    let Some(account) = account else {
        return Ok(None);
    };
    let reason = match &list {
        Some(list) => said(lang, "x9_vision_reason_staff_list", &[("name", &list.name)]),
        None => said(lang, "x9_vision_reason_staff_scam", &[]),
    };
    let target = Person::new(author_id, User::tag(&account));
    let chosen = Chosen {
        action,
        duration_min,
        source: Source::Vision,
    };
    let given = give(db, guild_id, (&target, author.as_ref()), chosen, &reason).await?;
    Ok(given.map(|action| label(action, duration_min)))
}

/// Whether the bot sanctioned the author a moment ago.
async fn was_just_sanctioned(
    db: &ADb,
    guild_id: &str,
    judged: &review::Model,
) -> Result<bool, Failure> {
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let bot_id = server::bot_id().await?;
    let since = now() - BETWEEN_SANCTIONS;
    let given = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId eq judged.author_id.as_str(),
        ModeratorUserId eq bot_id, CreatedAt gte since)
    .count(db)
    .await?;
    Ok(given > 0)
}

/// The sanction as the page says it.
fn label(action: &str, duration_min: Option<i32>) -> String {
    let lasts = match duration_min {
        Some(minutes) if minutes % 1440 == 0 => format!(" {} j", minutes / 1440),
        Some(minutes) if minutes % 60 == 0 => format!(" {} h", minutes / 60),
        Some(minutes) => format!(" {minutes} min"),
        None if matches!(action, "BAN" | "JAIL") => " permanent".to_string(),
        None => String::new(),
    };
    match action {
        "DELETE" => "Message supprimé".to_string(),
        "WARN" => "Avertissement".to_string(),
        "KICK" => "Expulsion".to_string(),
        "SOFTBAN" => "Softban".to_string(),
        "BAN" => format!("Bannissement{lasts}"),
        "JAIL" => format!("Quarantaine{lasts}"),
        _ => format!("Timeout{lasts}"),
    }
}
