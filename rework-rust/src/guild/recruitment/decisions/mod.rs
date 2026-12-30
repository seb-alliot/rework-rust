//! `PATCH …/recruitment/candidatures/{candidature_id}`: what the staff decides of an
//! application.
// Bot: recruitmentService.ts.
mod hiring;
mod interviews;
mod steps;
mod tutor;

use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use crate::candidatures::CandidatureInPath;
use base_bot::told::business_events::{BusinessEvent, announce};
use base_discord::server_content::server;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_questionnaires::{
    custom_form as form,
    recruitment_candidature::{self as candidature, CandidatureStatus},
};
use entities_team::staff_member;
use guild_core::{access::Own, language, network::data_server_of, provisioning::UnderWay};
use guild_recruitment_forms::{
    Doing, enter,
    open_positions::{count_accepted, follow_candidatures},
};
use member_notifications::{
    kinds::{APPLICATION_REJECTED, Kind, Severity},
    sending::{Notice, Ways, send_or_log},
};
use steps::Steps;

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// A text sent, `None` when it is left out or empty.
fn text<'a>(sent: &'a Value, name: &str) -> Option<&'a str> {
    let text = sent.get(name).and_then(Value::as_str).map(str::trim);
    text.filter(|text| !text.is_empty())
}

/// An application someone decides on.
struct Decision<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    data_id: &'a str,
    staff_data_id: &'a str,
    /// Who decides.
    actor_id: &'a str,
    lang: Lang,
    candidature: candidature::Model,
}

/// `{ action, … }`: `status_update`, `approve`, `reject`, `oral_pass`, `oral_fail` or
/// `assign_tutor`.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CandidatureInPath { candidature_id }): Path<CandidatureInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Writing).await?;
    // A second click would open another ticket, or take the candidate twice.
    let Some(_deciding) = UnderWay::start(&format!("candidature:{candidature_id}")) else {
        let why = t("api.candidature_being_decided");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let candidature =
        search!(candidature::Entity => Id eq candidature_id.as_str(), GuildId eq data_id.as_str())
            .first(db)
            .await?;
    let Some(candidature) = candidature else {
        let why = t("api.candidature_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let staff_data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let decision = Decision {
        engine: &engine,
        guild_id: &member.guild_id,
        data_id: &data_id,
        staff_data_id: &staff_data_id,
        actor_id: &member.session.user_id,
        lang: language::chosen(db, &member.guild_id).await,
        candidature,
    };
    let reason = text(&sent, "reason");
    match text(&sent, "action") {
        Some("status_update") => decision.change_status(&sent).await?,
        Some("approve") => {
            let account = text(&sent, "discordUserId");
            let account = account.ok_or_else(|| wrong("api.candidature_account_missing"))?;
            decision.approve(account).await?;
        }
        Some("reject") => decision.reject(reason).await?,
        Some("oral_pass") => {
            let place = (text(&sent, "hierarchyId"), text(&sent, "hierarchyGrade"));
            decision.pass(reason, place).await?;
        }
        Some("oral_fail") => decision.fail(reason).await?,
        Some("assign_tutor") => {
            let tutor = text(&sent, "tutorUserId");
            let tutor = tutor.ok_or_else(|| wrong("api.candidature_tutor_missing"))?;
            decision.assign_tutor(tutor).await?;
        }
        _ => return Err(wrong("api.candidature_action_unknown")),
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

impl Decision<'_> {
    fn db(&self) -> &ADb {
        &self.engine.db
    }

    fn said(&self, key: &str) -> String {
        self.lang.get(&format!("bot.y2_rec_{key}")).into_owned()
    }

    /// The application as `changes` leave it, in the name of who decides.
    async fn write(
        &self,
        mut changes: candidature::ActiveModel,
    ) -> Result<candidature::Model, DbErr> {
        changes.id = Set(self.candidature.id.clone());
        changes.processed_by_user_id = Set(Some(self.actor_id.to_string()));
        changes.update(self.db()).await
    }

    /// The form answered, when it is one of the dashboard.
    async fn form(&self) -> Result<Option<form::Model>, DbErr> {
        match self.candidature.custom_form_id.as_deref() {
            Some(form_id) => {
                search!(form::Entity => Id eq form_id, GuildId eq self.data_id)
                    .first(self.db())
                    .await
            }
            None => Ok(None),
        }
    }

    /// One candidate less waits: the position may open again.
    async fn follow_position(&self) {
        if let Some(form_id) = self.candidature.custom_form_id.as_deref() {
            follow_candidatures(self.db(), form_id).await;
        }
    }

    async fn server_name(&self) -> String {
        let server = server::server(self.guild_id).await.ok();
        let server = server.as_deref().and_then(Option::as_ref);
        server.map_or_else(|| self.guild_id.to_string(), |server| server.name.clone())
    }

    async fn tell(
        &self,
        user_id: &str,
        kind: &'static Kind,
        (title, message): (&str, &str),
        (severity, link): (Severity, &str),
    ) {
        let notice = Notice {
            guild_id: self.guild_id,
            user_id,
            kind,
            title,
            message,
            severity,
            link: Some(link),
            actor_id: Some(self.actor_id),
            data: None,
        };
        send_or_log(self.db(), notice, Ways::default()).await;
    }

    /// `{ status, notes? }`, as the notes of a card are saved.
    async fn change_status(&self, sent: &Value) -> Result<(), Failure> {
        let status = sent.get("status").and_then(Value::as_str);
        let status: Option<CandidatureStatus> = status.and_then(|status| status.parse().ok());
        let status = status.ok_or_else(|| wrong("api.candidature_status_unknown"))?;
        let becomes_accepted = status == CandidatureStatus::Approved;
        let notes = sent.get("notes").and_then(Value::as_str);

        let transaction = self.db().begin().await?;
        let before = search!(candidature::Entity => Id eq self.candidature.id.as_str())
            .into_select()
            .lock(sea_query::LockType::NoKeyUpdate)
            .one(&transaction)
            .await?;
        let was_accepted = before.is_some_and(|it| it.status == CandidatureStatus::Approved);
        let changes = candidature::ActiveModel {
            id: Set(self.candidature.id.clone()),
            status: Set(status),
            notes: notes.map_or(NotSet, |notes| Set(Some(notes.to_string()))),
            ..Default::default()
        };
        changes.update(&transaction).await?;
        transaction.commit().await?;

        match self.candidature.custom_form_id.as_deref() {
            Some(form_id) if becomes_accepted && !was_accepted => {
                count_accepted(self.db(), form_id).await;
            }
            _ => self.follow_position().await,
        }
        Ok(())
    }

    async fn reject(&self, reason: Option<&str>) -> Result<(), Failure> {
        self.write(candidature::ActiveModel {
            status: Set(CandidatureStatus::Rejected),
            rejection_reason: Set(reason.map(str::to_string)),
            ..Default::default()
        })
        .await?;
        self.follow_position().await;
        self.announce_refusal(reason.unwrap_or_default());

        if let Some(user_id) = self.candidature.discord_id.as_deref() {
            let key = if reason.is_some() {
                "rejected_reason"
            } else {
                "rejected_no_reason"
            };
            let message = self.said(key).replace("{guild}", &self.server_name().await);
            let message = message.replace("{reason}", reason.unwrap_or_default());
            let title = self.said("rejected_title");
            let shown = (Severity::Error, "/recruitment");
            self.tell(user_id, &APPLICATION_REJECTED, (&title, &message), shown)
                .await;
        }
        Ok(())
    }

    /// For the workflows of the server: without an account, they have nobody to act on.
    fn announce_refusal(&self, reason: &str) {
        let Some(user_id) = self.candidature.discord_id.clone() else {
            return;
        };
        let refused = BusinessEvent::RecruitmentRejected {
            candidature_id: self.candidature.id.clone(),
            user_id,
            staff_id: Some(self.actor_id.to_string()),
            reason: reason.to_string(),
        };
        announce(self.guild_id, &refused);
    }

    async fn steps(&self) -> Result<Steps, DbErr> {
        let form = self.form().await?;
        let flow = form
            .as_ref()
            .and_then(|form| form.recruitment_flow.as_ref());
        Ok(Steps::read(flow))
    }
}
