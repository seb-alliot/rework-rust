//! The interviews: the first one an application accepted leads to, the next ones, and
//! the ticket they are arranged in.
use runique::{chrono::Months, prelude::*};

use super::{Decision, steps::Step};
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Mentions, Message, post},
    server_content::server,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_questionnaires::recruitment_candidature::{
    self as candidature, CandidatureStatus, OralResult,
};
use entities_servers::guild;
use entities_team::staff_server_link as link;
use guild_tickets::cycle::{Actor, NotDone, Room, opening::open_room};
use member_notifications::kinds::{APPLICATION_ACCEPTED, APPLICATION_REJECTED, Severity};

/// Names the type of these tickets.
const INTERVIEW: &str = "recruitment-interview";
const BLUE: u32 = 0x58_65_F2;

impl Decision<'_> {
    /// Takes the application to its first step, or takes the candidate at once when
    /// there is none.
    pub(super) async fn approve(mut self, account: &str) -> Result<(), Failure> {
        self.candidature = self
            .write(candidature::ActiveModel {
                discord_id: Set(Some(account.to_string())),
                ..Default::default()
            })
            .await?;
        let steps = self.steps().await?;
        let Some(first) = steps.steps.first() else {
            return self.hire(None, (None, None)).await;
        };
        let ticket = if first.has_ticket {
            Some(self.open_ticket(account, first).await?)
        } else {
            None
        };
        let key = if ticket.is_some() {
            "validated_ticket"
        } else {
            "validated"
        };
        self.write(candidature::ActiveModel {
            status: Set(CandidatureStatus::Oral),
            step_index: Set(0),
            oral_result: Set(Some(OralResult::Pending)),
            ticket_channel_id: ticket.map_or(NotSet, |channel_id| Set(Some(channel_id))),
            ..Default::default()
        })
        .await?;
        self.follow_position().await;

        let title = self.said("validated_title");
        let message = self.said(key).replace("{step}", &first.name);
        let shown = (Severity::Success, "/recruitment");
        self.tell(account, &APPLICATION_ACCEPTED, (&title, &message), shown)
            .await;
        Ok(())
    }

    /// The step the application is at; the last one when the form has fewer now.
    fn place_in(&self, steps: &[Step]) -> usize {
        let at = usize::try_from(self.candidature.step_index).unwrap_or(0);
        at.min(steps.len().saturating_sub(1))
    }

    /// Leads to the next step; after the last one the candidate enters the staff, at
    /// `place`: a pole and a grade.
    pub(super) async fn pass(
        &self,
        reason: Option<&str>,
        place: (Option<&str>, Option<&str>),
    ) -> Result<(), Failure> {
        let steps = self.steps().await?.steps;
        let at = self.place_in(&steps);
        let Some(next) = steps.get(at + 1) else {
            return self.hire(reason, place).await;
        };
        let account = self.candidature.discord_id.as_deref();
        let ticket = match (account, &self.candidature.ticket_channel_id) {
            (None, _) if next.has_ticket => {
                return Err(Failure::wrong("api.candidature_no_account"));
            }
            (Some(account), None) if next.has_ticket => {
                Some(self.open_ticket(account, next).await?)
            }
            _ => None,
        };
        self.write(candidature::ActiveModel {
            step_index: Set(i32::try_from(at + 1).unwrap_or(i32::MAX)),
            ticket_channel_id: ticket.map_or(NotSet, |channel_id| Set(Some(channel_id))),
            oral_notes: reason.map_or(NotSet, |reason| Set(Some(reason.to_string()))),
            ..Default::default()
        })
        .await?;
        if let Some(account) = account {
            let title = self.said("next_title");
            let message = self.said("next_message").replace("{step}", &next.name);
            let message = message.replace("{guild}", &self.server_name().await);
            let shown = (Severity::Success, "/recruitment");
            self.tell(account, &APPLICATION_ACCEPTED, (&title, &message), shown)
                .await;
        }
        Ok(())
    }

    /// The candidate may apply again in a month.
    pub(super) async fn fail(&self, reason: Option<&str>) -> Result<(), Failure> {
        let steps = self.steps().await?.steps;
        let step = steps.get(self.place_in(&steps)).map(|step| &step.name);
        let step = step.cloned().unwrap_or_else(|| self.said("step_default"));
        // The last day of a shorter month stands for the ones it doesn't have.
        let again = now() + Months::new(1);
        let why = reason.map_or_else(|| format!("{step} : non concluant"), str::to_string);
        self.write(candidature::ActiveModel {
            oral_result: Set(Some(OralResult::Failed)),
            oral_notes: Set(reason.map(str::to_string)),
            status: Set(CandidatureStatus::Rejected),
            rejection_reason: Set(Some(why.clone())),
            reapply_after: Set(Some(again)),
            ..Default::default()
        })
        .await?;
        self.follow_position().await;
        self.announce_refusal(&why);

        if let Some(account) = self.candidature.discord_id.as_deref() {
            let title = self.said("step_failed_title").replace("{step}", &step);
            let mut message = self.said("step_failed").replace("{step}", &step);
            message = message.replace("{guild}", &self.server_name().await);
            if let Some(reason) = reason {
                message.push_str(&self.said("step_failed_reason").replace("{reason}", reason));
            }
            let again = again.and_utc().timestamp().to_string();
            message.push_str(&self.said("reapply").replace("{ts}", &again));
            let shown = (Severity::Error, "/recruitment");
            self.tell(account, &APPLICATION_REJECTED, (&title, &message), shown)
                .await;
        }
        Ok(())
    }

    /// Opens the ticket of the step and introduces the application in it. Gives its
    /// channel.
    async fn open_ticket(&self, account: &str, step: &Step) -> Result<String, Failure> {
        let db = self.db();
        let member = server::ask_member(self.guild_id, account).await?;
        let name = member
            .map(|member| member.shown_name().to_string())
            .or_else(|| self.candidature.username.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.said("candidate_default"));
        let category_id = search!(guild::Entity => Id eq self.guild_id)
            .into_select()
            .select_only()
            .column(guild::Column::RecruitmentCategoryId)
            .into_tuple::<Option<String>>()
            .one(db);
        // On the server of the staff when its link says so.
        let staff_category = search!(link::Entity =>
            MainGuildId eq self.guild_id, Enabled eq true, RecruitmentOnStaffServer eq true)
        .into_select()
        .select_only()
        .column(link::Column::StaffRecruitmentCategoryId)
        .into_tuple::<Option<String>>()
        .one(db);
        let (category_id, staff_category) = tokio::try_join!(category_id, staff_category)?;
        let room = Room {
            label: self.said("ticket_label"),
            category_id: category_id.flatten(),
            is_on_staff_server: staff_category.is_some(),
            staff_server_category_id: staff_category.flatten(),
        };
        let with = |key: &str| {
            let text = self.said(key).replace("{step}", &step.name);
            let text = text.replace("{id}", &self.candidature.id);
            text.replace("{userId}", account).replace("{user}", &name)
        };
        let (reason, description) = (with("ticket_reason"), with("ticket_desc"));
        let user = Actor {
            id: account,
            username: &name,
        };
        let opened = open_room(
            self.engine,
            self.guild_id,
            user,
            (INTERVIEW, room),
            (&reason, &description),
        )
        .await;
        let ticket = opened.map_err(|why| self.not_opened(why))?;
        let Some(channel_id) = ticket.channel_id else {
            let why = "salon du ticket introuvable".to_string();
            return Err(self.not_opened(NotDone::Failed(why)));
        };

        let applied_at = self.candidature.created_at.and_utc().timestamp();
        let introduction = Message::embed(Embed {
            title: with("ticket_title"),
            description: Some(with("ticket_embed").replace("{ts}", &applied_at.to_string())),
            color: BLUE,
            footer: Some(with("ticket_footer")),
            timestamp: iso_date(&now()),
            ..Embed::default()
        });
        let welcome = Message {
            mentions: Mentions::of_member(account),
            ..Message::text(with("ticket_welcome"))
        };
        for message in [introduction, welcome] {
            // The ticket is open: it goes on without its introduction.
            if let Err(error) = post(&channel_id, &message).await {
                tracing::warn!(%error, channel_id, "ticket de recrutement sans présentation");
            }
        }
        Ok(channel_id)
    }

    fn not_opened(&self, why: NotDone) -> Failure {
        match why {
            NotDone::Refused(why) => Failure::wrong_saying(&why),
            NotDone::Failed(why) => {
                tracing::error!(%why, guild_id = self.guild_id, "ticket de recrutement non ouvert");
                guild_staff_file::stopped("api.candidature_ticket_not_opened")
            }
        }
    }
}
