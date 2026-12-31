//! `POST /raid-protection/vision/reviews/{review_id}`: whether an image close to one the
//! server refuses is one of them. Its author is then treated as if it had been known.
// Bot: visionService.ts, `decideVisionReview`.
use runique::{
    aliases::ADb,
    prelude::*,
    sea_orm::TransactionTrait,
    translation::{current_lang, t, with_lang},
};
use sea_query::OnConflict;

use crate::{
    Doing,
    content::vision::{
        BLOCKED,
        handling::sanction::punish,
        known_pictures::{
            catalogue,
            promotion::{self, Shared},
        },
    },
    enter,
};
use base_bot::told::after_write::{VISION_REVIEW, tell_bot};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_protection::{scam_image_hash as image, vision_review as review};
use guild_core::{
    access::{InGuild, Own},
    journal, language,
    network::data_server,
};
use guild_moderation::bot_texts::said;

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

/// Decides a review from the dashboard.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    review_id: &str,
    is_refused: bool,
) -> Result<Decision, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let (guild_id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
    let (status, sanction) = match settle(db, guild_id, user_id, review_id, is_refused).await? {
        Settled::Done { status, sanction } => (status, sanction),
        Settled::Unknown => {
            let why = t("api.vision_review_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        }
        Settled::AlreadyHandled => {
            let lang = language::spoken_on(db, guild_id).await;
            let why = said(lang, "x9_vision_err_already_handled", &[]);
            return Err(Failure::refused(StatusCode::CONFLICT, &why));
        }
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

/// What became of a decision.
pub enum Settled {
    Done {
        status: &'static str,
        /// What the author got.
        sanction: Option<String>,
    },
    Unknown,
    AlreadyHandled,
}

/// Decides a review once: of two decisions sent together, the second is too late. The author
/// is sanctioned on `guild_id`, where the staff decides.
pub async fn settle(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    review_id: &str,
    is_refused: bool,
) -> Result<Settled, Failure> {
    let data_id = data_server(db, guild_id).await;
    let known = search!(review::Entity => Id eq review_id, GuildId eq data_id.as_str())
        .count(db)
        .await?;
    if known == 0 {
        return Ok(Settled::Unknown);
    }
    let lang = language::spoken_on(db, guild_id).await;

    let changes = db.begin().await?;
    let status = if is_refused { "CONFIRMED" } else { "DISMISSED" };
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
        return Ok(Settled::AlreadyHandled);
    };
    keep_image(&changes, &judged, is_refused, user_id).await?;
    changes.commit().await?;

    if is_refused && judged.list_id.is_none() {
        share(db, &judged).await;
    }
    catalogue::forget(db, guild_id).await;
    tell_bot(guild_id, VISION_REVIEW);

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
    Ok(Settled::Done { status, sanction })
}

/// Refuses the image on every server, once enough of them know it.
async fn share(db: &ADb, judged: &review::Model) {
    let shared = Shared {
        sha256: judged.sha256.clone(),
        first_hash: None,
        filename: None,
        fingerprint: judged.fingerprint.clone(),
        thumb: judged.thumb.clone(),
    };
    if let Err(error) = promotion::share(db, shared).await {
        tracing::error!(%error, "image confirmée non partagée");
    }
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
