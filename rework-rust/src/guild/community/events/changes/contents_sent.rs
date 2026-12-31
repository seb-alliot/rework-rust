//! The questions of a quiz and the challenges of a flag hunt, sent as a whole. They
//! replace the former ones; under way, those the players are on are corrected in place.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ActiveValue, DatabaseTransaction},
};

use super::unreadable;
use base_database::db::{now, short_id};
use base_web::response::{Failure, refused_by_rule};
use base_writing::sent_values::number;
use entities_community_life::{
    event::{EventStatus, EventType, Model},
    event_ctf_challenge as challenge, event_quiz_question as question,
};

const USUAL_POINTS: i32 = 100;

/// Writes the list `event` has, when it is sent.
pub(super) async fn write(
    transaction: &DatabaseTransaction,
    event: &Model,
    sent: &Value,
) -> Result<(), Failure> {
    let list = |name: &str| sent.get(name).and_then(Value::as_array);
    match event.kind {
        EventType::Quiz => match list("questions") {
            Some(sent) => write_questions(transaction, event, sent).await,
            None => Ok(()),
        },
        EventType::Ctf => match list("ctfChallenges") {
            Some(sent) => write_challenges(transaction, event, sent).await,
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

fn required(sent: &Value, name: &str) -> Result<String, Failure> {
    let text = sent.get(name).and_then(Value::as_str);
    text.map(str::to_string).ok_or_else(unreadable)
}

/// A text, `None` for an empty one.
fn optional(sent: &Value, name: &str) -> Option<String> {
    let text = sent.get(name)?.as_str()?;
    Some(text.to_string()).filter(|text| !text.is_empty())
}

/// A whole number the column can hold, `usual` for 0 and for what isn't one.
fn whole(sent: &Value, name: &str, usual: i32) -> i32 {
    let sent = number(sent.get(name)).filter(|number| *number != 0.0);
    // Out of bounds, `as` stops at the closest value.
    sent.map_or(usual, |number| number as i32)
}

fn question_in(sent: &Value) -> Result<question::ActiveModel, Failure> {
    let options = sent.get("options").filter(|options| options.is_array());
    Ok(question::ActiveModel {
        text: Set(required(sent, "text")?),
        options: Set(options.cloned().unwrap_or_else(|| json!([]))),
        correct_option_index: Set(whole(sent, "correctOptionIndex", 0)),
        image_url: Set(optional(sent, "imageUrl")),
        ..Default::default()
    })
}

fn challenge_in(sent: &Value) -> Result<challenge::ActiveModel, Failure> {
    Ok(challenge::ActiveModel {
        title: Set(required(sent, "title")?),
        description: Set(optional(sent, "description").unwrap_or_default()),
        flag: Set(required(sent, "flag")?),
        points: Set(whole(sent, "points", USUAL_POINTS)),
        role_id_reward: Set(optional(sent, "roleIdReward")),
        xp_reward: Set(whole(sent, "xpReward", 0)),
        image_url: Set(optional(sent, "imageUrl")),
        updated_at: Set(now()),
        ..Default::default()
    })
}

async fn write_questions(
    transaction: &DatabaseTransaction,
    event: &Model,
    sent: &[Value],
) -> Result<(), Failure> {
    let event_id = event.id.as_str();
    if event.status == EventStatus::Ongoing {
        let current = question::Entity::find()
            .filter(question::Column::EventId.eq(event_id))
            .order_by_asc(question::Column::SortOrder)
            .all(transaction)
            .await?;
        for (current, sent) in current.into_iter().zip(sent) {
            let row = question::ActiveModel {
                id: ActiveValue::Unchanged(current.id),
                ..question_in(sent)?
            };
            row.update(transaction).await.map_err(refused_by_rule)?;
        }
        return Ok(());
    }
    let rows = sent
        .iter()
        .zip(0..)
        .map(|(sent, place)| {
            Ok(question::ActiveModel {
                id: Set(short_id()),
                event_id: Set(event_id.to_string()),
                sort_order: Set(place),
                ..question_in(sent)?
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    question::Entity::delete_many()
        .filter(question::Column::EventId.eq(event_id))
        .exec(transaction)
        .await?;
    if !rows.is_empty() {
        question::Entity::insert_many(rows)
            .exec_without_returning(transaction)
            .await
            .map_err(refused_by_rule)?;
    }
    Ok(())
}

async fn write_challenges(
    transaction: &DatabaseTransaction,
    event: &Model,
    sent: &[Value],
) -> Result<(), Failure> {
    let event_id = event.id.as_str();
    if event.status == EventStatus::Ongoing {
        let current = challenge::Entity::find()
            .filter(challenge::Column::EventId.eq(event_id))
            .order_by_asc(challenge::Column::SortOrder)
            .all(transaction)
            .await?;
        for (current, sent) in current.into_iter().zip(sent) {
            let row = challenge::ActiveModel {
                id: ActiveValue::Unchanged(current.id),
                ..challenge_in(sent)?
            };
            row.update(transaction).await.map_err(refused_by_rule)?;
        }
        return Ok(());
    }
    let rows = sent
        .iter()
        .zip(0..)
        .map(|(sent, place)| {
            Ok(challenge::ActiveModel {
                id: Set(short_id()),
                event_id: Set(event_id.to_string()),
                sort_order: Set(place),
                created_at: Set(now()),
                ..challenge_in(sent)?
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    challenge::Entity::delete_many()
        .filter(challenge::Column::EventId.eq(event_id))
        .exec(transaction)
        .await?;
    if !rows.is_empty() {
        challenge::Entity::insert_many(rows)
            .exec_without_returning(transaction)
            .await
            .map_err(refused_by_rule)?;
    }
    Ok(())
}
