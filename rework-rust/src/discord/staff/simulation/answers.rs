//! The answer of the moderator in training to an incident.
use runique::prelude::*;

use base_database::db::now;
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use entities_team::{
    simulation_answer as answer, simulation_scenario as scenario, simulation_session as session,
};

use super::{
    incidents::BUTTON,
    scoring::{Answer, mark},
    sessions::RUNNING,
    steps::read,
};

/// `sim:{session}:{step}:{action}[:{minutes}]`
pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let mut parts = call
        .custom_id
        .strip_prefix(BUTTON)
        .unwrap_or_default()
        .split(':');
    let (Some(session_id), Some(index), Some(action)) = (parts.next(), parts.next(), parts.next())
    else {
        return Ok(());
    };
    let Ok(index) = index.parse::<usize>() else {
        return Ok(());
    };
    let minutes = parts.next().and_then(|minutes| minutes.parse().ok());
    let told = match keep(call, session_id, index, action, minutes).await? {
        Kept::Marked { is_correct, reason } => {
            let sign = if is_correct { "✅" } else { "📝" };
            format!("{sign} {reason}")
        }
        Kept::OfAnother => format!("❌ {}", said(call.lang, "x9_sim_err_other_mod")),
        Kept::Over => said(call.lang, "x2_ih_sim_step_done"),
    };
    call.answer_privately(&Message::text(told)).await
}

enum Kept {
    Marked {
        is_correct: bool,
        reason: String,
    },
    /// The session is of another moderator.
    OfAnother,
    /// The session is closed, or the step already answered.
    Over,
}

async fn keep(
    call: &ComponentCall,
    session_id: &str,
    index: usize,
    action: &str,
    mute_minutes: Option<i32>,
) -> Result<Kept, Failed> {
    let db = &call.engine.db;
    let running = search!(session::Entity => Id eq session_id, Status eq RUNNING);
    let Some(running) = running.first(db).await? else {
        return Ok(Kept::Over);
    };
    if running.trainee_id != call.user_id {
        return Ok(Kept::OfAnother);
    }
    let asked = search!(answer::Entity => SessionId eq session_id, StepIndex eq index as i32);
    let played = search!(scenario::Entity => Id eq running.scenario_id.as_str());
    let (asked, played) = tokio::try_join!(asked.first(db), played.first(db))?;
    let steps = played.map_or_else(Vec::new, |played| read(&played.steps));
    let (Some(asked), Some(step)) = (asked, steps.get(index)) else {
        return Ok(Kept::Over);
    };

    let answered_at = now();
    let waited = (answered_at - asked.posted_at).num_milliseconds();
    let given = Answer {
        action: action.to_owned(),
        mute_minutes,
        response_ms: i32::try_from(waited).unwrap_or(i32::MAX).max(0),
    };
    let mark = mark(step, &given);
    // Discord can send the same click twice: only the first counts.
    let written = answer::Entity::update_many()
        .set(answer::ActiveModel {
            chosen_action: Set(Some(given.action)),
            chosen_minutes: Set(given.mute_minutes),
            correct: Set(mark.is_correct),
            partially_correct: Set(mark.is_partial),
            points: Set(mark.points as i32),
            slow: Set(mark.is_slow),
            reason: Set(mark.reason.clone()),
            response_ms: Set(given.response_ms),
            answered_at: Set(Some(answered_at)),
            ..Default::default()
        })
        .filter(answer::Column::Id.eq(asked.id))
        .filter(answer::Column::AnsweredAt.is_null())
        .exec(db)
        .await?;
    Ok(match written.rows_affected {
        0 => Kept::Over,
        _ => Kept::Marked {
            is_correct: mark.is_correct,
            reason: mark.reason,
        },
    })
}
