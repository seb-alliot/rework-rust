//! Who tutors a candidate once they are in the staff.
// Bot: recruitmentService.ts, `assignTutor`.
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::Decision;
use base_web::response::Failure;
use entities_questionnaires::recruitment_candidature as candidature;
use entities_team::{
    staff_member,
    testing_period::{self as period, TestingPeriodStatus},
};
use guild_staff_file::stopped;
use member_notifications::{
    kinds::{Severity, TUTOR_ASSIGNED},
    sending::{Notice, Ways, send_or_log},
};

impl Decision<'_> {
    pub(super) async fn assign_tutor(&self, tutor_user_id: &str) -> Result<(), Failure> {
        let db = self.db();
        let newcomer = self.candidature.staff_member_id.as_deref();
        let newcomer = newcomer.ok_or_else(|| stopped("api.candidature_not_in_staff"))?;
        let tutor = search!(staff_member::Entity =>
            GuildId eq self.staff_data_id, UserId eq tutor_user_id, asc CreatedAt)
        .into_select()
        .select_only()
        .column(staff_member::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
        let tutor = tutor.ok_or_else(|| stopped("api.candidature_tutor_not_in_staff"))?;

        let transaction = db.begin().await?;
        // The trials stay with their own server, even inside a network.
        let ongoing = search!(period::Entity =>
            GuildId eq self.guild_id,
            StaffUserId eq newcomer,
            Status eq TestingPeriodStatus::Ongoing,
            asc CreatedAt)
        .into_select()
        .one(&transaction)
        .await?;
        if let Some(ongoing) = ongoing {
            period::ActiveModel {
                id: Set(ongoing.id),
                mentor_id: Set(Some(tutor.clone())),
                ..Default::default()
            }
            .update(&transaction)
            .await?;
        }
        candidature::ActiveModel {
            id: Set(self.candidature.id.clone()),
            assigned_tutor_id: Set(Some(tutor)),
            ..Default::default()
        }
        .update(&transaction)
        .await?;
        transaction.commit().await?;

        let name = self.candidature.username.as_deref().unwrap_or_default();
        let notice = Notice {
            guild_id: self.guild_id,
            user_id: tutor_user_id,
            kind: &TUTOR_ASSIGNED,
            title: &self.said("tutor_title"),
            message: &self.said("tutor_message").replace("{user}", name),
            severity: Severity::Info,
            link: Some("/recruitment"),
            actor_id: None,
            data: None,
        };
        send_or_log(db, notice, Ways::default()).await;
        Ok(())
    }
}
