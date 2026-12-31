//! A session, from its start to its report. The incidents are posted through a webhook, to
//! show under the names of fake members, in the sandbox channel and nowhere else.
use std::time::Duration;

use runique::{prelude::*, translation::Lang};

use base_database::db::{now, short_id};
use base_discord::requests::{
    messages::{self, Message},
    webhooks::{self, WebhookKey},
};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::CommandCall};
use entities_team::{
    simulation_answer as answer, simulation_config as config, simulation_scenario as scenario,
    simulation_session as session,
};
use guild_core::network::data_server;

use super::{
    incidents, report,
    scoring::{Answer, sum_up},
    steps::{Step, read},
};

pub const RUNNING: &str = "RUNNING";
const COMPLETED: &str = "COMPLETED";
const ABANDONED: &str = "ABANDONED";

const WEBHOOK: &str = "Kotbo Simulation";
const LONGEST_DELAY: f64 = 600.0;

pub enum Start {
    Done,
    /// Why, by the end of the name of its text.
    Refused(&'static str),
}

/// Starts the scenario in the channel of the call, for who calls. The incidents then come by
/// themselves.
pub async fn start(call: &CommandCall, guild_id: &str, scenario_id: &str) -> Result<Start, Failed> {
    let db = &call.engine.db;
    let data_id = data_server(db, guild_id).await;
    let settings = search!(config::Entity => GuildId eq data_id.as_str())
        .first(db)
        .await?;
    let Some(settings) = settings.filter(|settings| settings.enabled) else {
        return Ok(Start::Refused("disabled"));
    };
    // Nothing is ever posted out of the sandbox.
    let Some(channel_id) = settings
        .test_channel_id
        .filter(|sandbox| call.channel_ids.first() == Some(sandbox))
    else {
        return Ok(Start::Refused("channel"));
    };
    let chosen = search!(scenario::Entity =>
        Id eq scenario_id,
        GuildId eq data_id.as_str(),
        Enabled eq true,
    );
    let Some(chosen) = chosen.first(db).await? else {
        return Ok(Start::Refused("scenario"));
    };
    let steps = read(&chosen.steps);
    if steps.is_empty() {
        return Ok(Start::Refused("no_steps"));
    }
    if running_of(db, &data_id, &call.user_id).await?.is_some() {
        return Ok(Start::Refused("running"));
    }

    let most_points: f64 = steps.iter().map(Step::most_points).sum();
    let started = session::ActiveModel {
        // Read in the identifiers of the buttons.
        id: Set(short_id()),
        guild_id: Set(data_id),
        scenario_id: Set(chosen.id),
        trainee_id: Set(call.user_id.clone()),
        trainee_name: Set(call.user_tag()),
        channel_id: Set(channel_id.clone()),
        max_score: Set(most_points as i32),
        started_at: Set(now()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let playing = Playing {
        engine: call.engine.clone(),
        session_id: started.id,
        channel_id,
        steps,
        last_wait: Duration::from_secs(settings.step_timeout_seconds.max(0) as u64),
        lang: call.lang,
    };
    tokio::spawn(async move {
        if let Err(error) = playing.play().await {
            tracing::error!(%error, session = playing.session_id, "simulation interrompue");
        }
    });
    Ok(Start::Done)
}

async fn running_of(
    db: &ADb,
    data_id: &str,
    trainee_id: &str,
) -> Result<Option<session::Model>, DbErr> {
    let running = search!(session::Entity =>
        GuildId eq data_id,
        TraineeId eq trainee_id,
        Status eq RUNNING,
    );
    running.first(db).await
}

/// Stops the session of the member, with its report. `false` when they have none.
pub async fn stop(call: &CommandCall, guild_id: &str) -> Result<bool, Failed> {
    let db = &call.engine.db;
    let data_id = data_server(db, guild_id).await;
    let Some(running) = running_of(db, &data_id, &call.user_id).await? else {
        return Ok(false);
    };
    close(db, &running.id, ABANDONED, call.lang).await?;
    Ok(true)
}

struct Playing {
    engine: AEngine,
    session_id: String,
    channel_id: String,
    steps: Vec<Step>,
    /// Left to answer the last incident.
    last_wait: Duration,
    lang: Lang,
}

impl Playing {
    async fn play(&self) -> Result<(), Failed> {
        let db = &self.engine.db;
        let Some(webhook) = self.webhook().await else {
            let ended = [
                (session::Column::Status, ABANDONED.into()),
                (session::Column::CompletedAt, now().into()),
            ];
            self.write(ended).await?;
            let why = Message::text(said(self.lang, "x9_sim_webhook_failed"));
            messages::post(&self.channel_id, &why).await?;
            return Ok(());
        };
        let known = [(session::Column::WebhookId, webhook.id().into())];
        self.write(known).await?;

        let mut posted = Vec::new();
        for (index, step) in self.steps.iter().enumerate() {
            let delay = step.delay_seconds.clamp(0.0, LONGEST_DELAY);
            tokio::time::sleep(Duration::from_secs_f64(delay)).await;
            // Stopped in the meantime.
            if !self.is_running().await? {
                return Ok(());
            }
            match self.post(&webhook, index, step, &mut posted).await {
                Ok(()) => {}
                Err(error) => {
                    let session = &self.session_id;
                    tracing::error!(%error, session, index, "incident non posté");
                }
            }
        }
        tokio::time::sleep(self.last_wait).await;
        close(db, &self.session_id, COMPLETED, self.lang).await
    }

    async fn webhook(&self) -> Option<WebhookKey> {
        let reason = said(self.lang, "x9_sim_webhook_reason");
        match webhooks::own(&self.channel_id, WEBHOOK, &reason).await {
            Ok(webhook) => webhook.key(),
            Err(error) => {
                tracing::error!(%error, channel = self.channel_id, "webhook impossible");
                None
            }
        }
    }

    async fn is_running(&self) -> Result<bool, DbErr> {
        let running = search!(session::Entity => Id eq self.session_id.as_str(), Status eq RUNNING);
        Ok(running.count(&self.engine.db).await? > 0)
    }

    async fn post(
        &self,
        webhook: &WebhookKey,
        index: usize,
        step: &Step,
        posted: &mut Vec<String>,
    ) -> Result<(), Failed> {
        let message_id = incidents::post(webhook, &self.session_id, index, step, self.lang).await?;
        posted.push(message_id);
        answer::ActiveModel {
            id: Set(short_id()),
            session_id: Set(self.session_id.clone()),
            step_index: Set(index as i32),
            step_id: Set(step.id.clone()),
            step_kind: Set(step.kind.clone()),
            expected_action: Set(step.expected.action.clone()),
            expected_minutes: Set(step.expected.mute_minutes.map(|minutes| minutes as i32)),
            max_points: Set(step.most_points() as i32),
            posted_at: Set(now()),
            ..Default::default()
        }
        .insert(&self.engine.db)
        .await?;
        self.write([
            (session::Column::CurrentStep, (index as i32).into()),
            (session::Column::PostedMessageIds, posted.clone().into()),
        ])
        .await?;
        Ok(())
    }

    /// Writes on the session while it runs.
    async fn write(
        &self,
        changes: impl IntoIterator<Item = (session::Column, sea_query::Value)>,
    ) -> Result<(), DbErr> {
        let mut written = session::Entity::update_many()
            .filter(session::Column::Id.eq(self.session_id.as_str()))
            .filter(session::Column::Status.eq(RUNNING));
        for (column, value) in changes {
            written = written.col_expr(column, sea_query::Expr::value(value));
        }
        written.exec(&self.engine.db).await?;
        Ok(())
    }
}

/// Closes a session that runs: its marks are saved, its report posted, and the fake messages
/// taken away. The steps without an answer are missed.
async fn close(db: &ADb, session_id: &str, status: &str, lang: Lang) -> Result<(), Failed> {
    let running = search!(session::Entity => Id eq session_id, Status eq RUNNING);
    let Some(closed) = running.first(db).await? else {
        return Ok(());
    };
    let played = search!(scenario::Entity => Id eq closed.scenario_id.as_str()).first(db);
    let given = search!(answer::Entity => SessionId eq session_id).all(db);
    let (played, given) = tokio::try_join!(played, given)?;
    let steps = played.map_or_else(Vec::new, |played| read(&played.steps));
    let mut answers = vec![None; steps.len()];
    for one in given {
        let place = usize::try_from(one.step_index).ok();
        if let Some(place) = place.and_then(|index| answers.get_mut(index)) {
            *place = one.answered_at.and(one.chosen_action).map(|action| Answer {
                action,
                mute_minutes: one.chosen_minutes,
                response_ms: one.response_ms,
            });
        }
    }
    let result = sum_up(&steps, &answers);

    let written = session::Entity::update_many()
        .set(session::ActiveModel {
            status: Set(status.to_owned()),
            current_step: Set(-1),
            completed_at: Set(Some(now())),
            score: Set(result.points as i32),
            max_score: Set(result.most_points as i32),
            score_percent: Set(result.percent),
            correct_count: Set(result.correct),
            partial_count: Set(result.partial),
            missed_count: Set(result.missed),
            average_response_ms: Set(result.average_ms),
            advice: Set(Some(result.advice.clone())),
            ..Default::default()
        })
        .filter(session::Column::Id.eq(session_id))
        .filter(session::Column::Status.eq(RUNNING))
        .exec(db)
        .await?;
    // Closed by the other of its end and `/simulation stop`.
    if written.rows_affected == 0 {
        return Ok(());
    }

    let drawn = report::drawn(lang, &closed.trainee_name, &result);
    if let Err(error) = messages::post(&closed.channel_id, &drawn).await {
        tracing::warn!(%error, session_id, "rapport de simulation non posté");
    }
    for message_id in closed.posted_message_ids.unwrap_or_default() {
        if let Err(error) = messages::remove(&closed.channel_id, &message_id, "").await {
            tracing::warn!(%error, session_id, "faux message non retiré");
        }
    }
    Ok(())
}
