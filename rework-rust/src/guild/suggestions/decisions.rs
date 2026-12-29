//! `POST /suggestions/{suggestion_id}/resolve`: what the staff decides, and may change.
//!
//! An accepted suggestion can be told made, a refused one looked at again. Put back to
//! wait, it loses its answer and takes votes again.
use runique::sea_orm::PartialModelTrait;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{
    Listed, SUGGESTIONS, author_notice,
    overview::{self, OwnSettings},
    public_message::{self, Look, Published},
    status::{RewardMove, Status},
    suggestions_as_json,
    voters::{SuggestionInPath, not_found},
};
use base_bot::told::{
    after_write::tell_site,
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::length;
use entities_community_life::{
    suggestion::{Column, Entity, Model},
    suggestion_config as config,
};
use guild_core::{access::Own, features::sections::Sections, journal, network::data_server};
use guild_progression::member_gains::{self, Gains};

const LONGEST_RESPONSE: usize = 1000;

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// The pages of the dashboard and the community site show the suggestions.
pub(crate) fn tell_changed(guild_id: &str) {
    tell_pages(guild_id, live_updates::SUGGESTIONS);
    tell_site(guild_id, "module:suggestions");
}

/// What was given to the author for the suggestion.
pub(crate) fn reward_of(suggestion: &Model) -> Gains {
    Gains {
        xp: i64::from(suggestion.xp_granted),
        coins: i64::from(suggestion.coins_granted),
    }
}

/// The status and the answer sent.
fn decision_in(sent: &Value) -> Result<(Status, Option<String>), Failure> {
    let status = sent["status"].as_str().and_then(Status::sent);
    let status = status.ok_or_else(|| bad_request(&t("api.suggestion_status_invalid")))?;
    let response = match &sent["responseText"] {
        Value::Null => "",
        Value::String(response) => response.trim(),
        _ => return Err(bad_request(&t("api.suggestion_comment_invalid"))),
    };
    if length(response) > LONGEST_RESPONSE {
        let longest = LONGEST_RESPONSE.to_string();
        let why = tf("api.suggestion_comment_too_long", &[&longest]);
        return Err(bad_request(&why));
    }
    Ok((
        status,
        Some(response.to_string()).filter(|response| !response.is_empty()),
    ))
}

/// Writes the decision. The row is only of the server `data_id`.
async fn write(
    db: &ADb,
    id: &str,
    status: Status,
    response: Option<String>,
    decided_by: &str,
) -> Result<(), Failure> {
    let decided = status != Status::Pending;
    let written = Entity::update_many()
        .col_expr(Column::Status, Expr::value(status.name()))
        .col_expr(
            Column::ResponseText,
            Expr::value(response.filter(|_| decided)),
        )
        .col_expr(
            Column::RespondedById,
            Expr::value(decided.then(|| decided_by.to_string())),
        )
        .col_expr(Column::RespondedAt, Expr::value(decided.then(now)))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;
    if written.rows_affected == 0 {
        return Err(not_found());
    }
    Ok(())
}

/// Changes what the row says was given, from `before` to `after`; `false` when another
/// decision did it first.
async fn change_reward(db: &ADb, id: &str, before: Gains, after: Gains) -> Result<bool, DbErr> {
    let changed = Entity::update_many()
        .col_expr(Column::XpGranted, Expr::value(after.xp as i32))
        .col_expr(Column::CoinsGranted, Expr::value(after.coins as i32))
        .filter(Column::Id.eq(id))
        .filter(Column::XpGranted.eq(before.xp as i32))
        .filter(Column::CoinsGranted.eq(before.coins as i32))
        .exec(db)
        .await?;
    Ok(changed.rows_affected > 0)
}

/// Gives the author their reward, or takes it back. Two decisions at once read the same
/// status: each first writes the reward on the row, and only the one that does it pays.
/// Only what was given is taken back, even once the settings changed.
async fn settle_reward(
    engine: &AEngine,
    guild_id: &str,
    before: &Model,
    status: Status,
    settings: &OwnSettings<'_>,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let (id, author) = (before.id.as_str(), before.user_id.as_str());
    let nothing = Gains::default();
    match Status::saved(&before.status).reward_after(status) {
        Some(RewardMove::Give) => {
            let promised = Gains {
                xp: i64::from(settings.reward_xp),
                coins: i64::from(settings.reward_coins),
            };
            if (promised.xp > 0 || promised.coins > 0)
                && change_reward(db, id, nothing, promised).await?
            {
                let channel_id = before.channel_id.as_deref();
                let given =
                    member_gains::give(engine, guild_id, author, promised, channel_id).await;
                // A module that is off gives nothing: the row says what was given.
                change_reward(db, id, promised, given).await?;
            }
        }
        Some(RewardMove::TakeBack) => {
            let given = reward_of(before);
            if (given.xp > 0 || given.coins > 0) && change_reward(db, id, given, nothing).await? {
                member_gains::take_back(engine, guild_id, author, given).await;
            }
        }
        None => {}
    }
    Ok(())
}

fn announce_decision(guild_id: &str, decided: &Model, before: Status, decided_by: &str) {
    let votes = |voters: &Option<Vec<String>>| voters.as_ref().map_or(0, Vec::len) as i64;
    let event = BusinessEvent::SuggestionResolved {
        suggestion_id: decided.id.clone(),
        user_id: decided.user_id.clone(),
        username: decided.username.clone(),
        title: decided.title.clone(),
        category: decided.category.clone(),
        content: decided.content.clone(),
        status: Status::saved(&decided.status).name(),
        previous_status: before.name(),
        response_text: decided.response_text.clone().unwrap_or_default(),
        responded_by_id: Some(decided_by.to_string()),
        upvotes: votes(&decided.upvoters),
        downvotes: votes(&decided.downvoters),
    };
    announce(guild_id, &event);
}

/// The suggestion `id` as `P` reads it.
async fn read_as<P: PartialModelTrait>(db: &ADb, id: &str) -> Result<P, Failure> {
    let read = Entity::find_by_id(id)
        .into_partial_model::<P>()
        .one(db)
        .await?;
    read.ok_or_else(not_found)
}

/// `POST /suggestions/{suggestion_id}/resolve`: by an administrator, or who moderates the
/// suggestions.
pub async fn resolve(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(asked): Path<SuggestionInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sections = Sections::of(db, &member, SUGGESTIONS).await?;
    let id = asked.checked()?;
    if !member.access.can_manage_settings()
        && !sections.may_moderate(SUGGESTIONS, member.access.can_moderate())
    {
        let why = t("api.suggestion_moderators_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let (status, response) = decision_in(&sent)?;
    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let settings = overview::settings(saved.as_ref(), None);
    if settings.require_comment && status != Status::Pending && response.is_none() {
        return Err(bad_request(&t("api.suggestion_comment_required")));
    }

    // One of another server isn't found.
    let data_id = data_server(db, guild_id).await;
    let before = search!(Entity => Id eq id.as_str(), GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    let previous = Status::saved(&before.status);
    let changes = status.name() != before.status;
    let decided_by = member.session.user_id.as_str();
    write(db, &id, status, response, decided_by).await?;
    settle_reward(&engine, guild_id, &before, status, &settings).await?;
    tell_changed(guild_id);

    let decided = Entity::find_by_id(id.as_str()).one(db).await?;
    let decided = decided.ok_or_else(not_found)?;
    if changes && status != Status::Pending {
        announce_decision(guild_id, &decided, previous, decided_by);
    }
    let look = Look::of(db, guild_id, settings.vote_while_approved).await;
    let published: Published = read_as(db, &id).await?;
    public_message::refresh_or_log(db, &look, &published).await;
    if changes {
        author_notice::tell_author(guild_id, &decided, look.lang, settings.notify_author).await;
    }

    let action = if status == Status::Pending {
        "Réouverture suggestion"
    } else {
        "Décision suggestion"
    };
    let details = format!(
        "Suggestion {id} : {} -> {}.",
        previous.name(),
        status.name()
    );
    journal::note_by_hand(db, &member, "Suggestions", action, &details).await;
    let listed: Listed = read_as(db, &id).await?;
    let shown = suggestions_as_json(db, guild_id, vec![listed]).await?;
    Ok(Json(json!({ "suggestion": shown.first() })).into_response())
}
