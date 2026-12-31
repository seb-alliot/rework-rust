//! The word sent to who made an automation when it breaks, once until it works again: each
//! trigger would fail in turn, and drown what matters.
// Bot: workflowService.ts, `alertWorkflowFailure`; workflow/failureAlert.ts.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use super::places;
use base_redis::server_language;
use base_settings::SETTINGS;
use base_writing::sent_values::cut_text;
use discord_shared::language::{said_with, spoken};
use entities_automations::workflow;
use member_notifications::{
    kinds::{Severity, WORKFLOW_FAILED},
    sending::{Notice, Ways, send_or_log},
};

const LONGEST_ERROR: usize = 300;

/// An automation that failed, as it was before.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "workflow::Entity")]
pub struct Broken {
    name: String,
    /// Emptied by each success: there is one when it was broken already.
    last_error: Option<String>,
    created_by_id: Option<String>,
}

impl Broken {
    pub async fn read<C: ConnectionTrait>(
        db: &C,
        workflow_id: &str,
    ) -> Result<Option<Self>, DbErr> {
        workflow::Entity::find_by_id(workflow_id)
            .into_partial_model()
            .one(db)
            .await
    }
}

/// Doesn't wait for it: a word that is lost must not break the run it is about.
pub fn tell(
    engine: &AEngine,
    here: &str,
    [workflow_id, execution_id]: [&str; 2],
    broken: Broken,
    why: &str,
) {
    let author = broken.created_by_id.filter(|author| !author.is_empty());
    let Some(author) = author.filter(|_| broken.last_error.is_none()) else {
        return;
    };
    let (engine, here) = (engine.clone(), here.to_string());
    let why = cut_text(why, LONGEST_ERROR).to_string();
    let group_key = format!("workflow-failed:{workflow_id}");
    // A whole address: who makes automations isn't always in the staff.
    let link = format!(
        "{}/triggers?workflow={workflow_id}&execution={execution_id}&guild={here}",
        SETTINGS.dashboard_url
    );
    places::start(async move {
        let chosen = server_language::chosen(&engine, &here).await;
        let lang = spoken(chosen.as_deref(), None);
        let title = said_with(
            lang,
            "ntf_workflow_failed_title",
            &[("name", broken.name.as_str())],
        );
        let message = said_with(
            lang,
            "ntf_workflow_failed_message",
            &[("error", why.as_str())],
        );
        let notice = Notice {
            guild_id: &here,
            user_id: &author,
            kind: &WORKFLOW_FAILED,
            title: &title,
            message: &message,
            severity: Severity::Warning,
            link: Some(&link),
            actor_id: None,
            data: None,
        };
        let ways = Ways {
            group_key: Some(&group_key),
            ..Ways::default()
        };
        send_or_log(&engine.db, notice, ways).await;
    });
}
