//! The sanctions nobody wrote the report of: their moderator is reminded after three days,
//! then every day, and the managers are told once after seven.
// Bot: sanctionService.ts, `checkMissingReports`.
use runique::{
    chrono::{SubsecRound, TimeDelta},
    prelude::{serde_json::json, *},
    sea_orm::{Condition, QueryTrait},
    translation::Lang,
};
use sea_query::ExprTrait;

use crate::{
    applied_sanctions::{is_bot, reports_asked_for},
    bot_texts::said,
};
use base_database::db::now;
use entities_sanctions::{
    sanction::{ActiveModel, Column, Entity, Model, SanctionType},
    sanction_report as report,
};
use entities_team::staff_member as staff;
use guild_core::{
    language,
    network::{data_server, data_server_of},
};
use member_notifications::{
    kinds::{SANCTION_REPORT_MISSING, SANCTION_REPORT_OVERDUE},
    sending::{Notice, Severity, send},
};

const REMINDED_AFTER: TimeDelta = TimeDelta::days(3);
const REMINDED_EVERY: TimeDelta = TimeDelta::days(1);
const ESCALATED_AFTER: TimeDelta = TimeDelta::days(7);

/// The grades told of a report that never came.
const MANAGERS: [&str; 5] = [
    "Manager",
    "Admin",
    "Administrateur",
    "Direction",
    "Fondateur",
];

pub async fn chase(db: &ADb) -> Result<(), DbErr> {
    // To the thousandth, as the database keeps it: it is compared to what was written.
    let at = now().trunc_subsecs(3);
    let waiting = Entity::find()
        .filter(Column::CreatedAt.lte(at - REMINDED_AFTER))
        .filter(Column::Kind.is_in([
            SanctionType::Ban,
            SanctionType::TempBan,
            SanctionType::Kick,
            SanctionType::Timeout,
        ]))
        .filter(has_no_report())
        .filter(
            to_remind(at).add(
                Condition::all()
                    .add(Column::CreatedAt.lte(at - ESCALATED_AFTER))
                    .add(Column::ManagerReportEscalatedAt.is_null()),
            ),
        )
        .all(db)
        .await?;
    // Many of them come from the same few servers.
    let mut servers: HashMap<String, Option<Server>> = HashMap::new();
    for given in waiting {
        let guild_id = given.origin_guild_id.as_deref().unwrap_or(&given.guild_id);
        if !servers.contains_key(guild_id) {
            let server = Server::read(db, guild_id).await?;
            servers.insert(guild_id.to_string(), server);
        }
        let Some(Some(server)) = servers.get(guild_id) else {
            continue;
        };
        if server.skips_bots && is_bot(db, &server.data_id, &given.target_user_id).await? {
            continue;
        }
        let missing = Missing {
            db,
            guild_id,
            server,
            given: &given,
            at,
        };
        missing.remind().await?;
        if given.created_at <= at - ESCALATED_AFTER {
            missing.escalate().await?;
        }
    }
    Ok(())
}

/// What is known of a server that wants its reports.
struct Server {
    data_id: String,
    lang: Lang,
    skips_bots: bool,
}

impl Server {
    /// `None` when it asks for no report.
    async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        let (wanted, skips_bots) = reports_asked_for(db, guild_id).await?;
        if !wanted {
            return Ok(None);
        }
        Ok(Some(Self {
            data_id: data_server(db, guild_id).await,
            lang: language::chosen(db, guild_id).await,
            skips_bots,
        }))
    }
}

struct Missing<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    server: &'a Server,
    given: &'a Model,
    at: NaiveDateTime,
}

impl Missing<'_> {
    fn target(&self) -> &str {
        let given = self.given;
        given.target_tag.as_deref().unwrap_or(&given.target_user_id)
    }

    /// Asks the moderator again, unless they were today.
    async fn remind(&self) -> Result<(), DbErr> {
        let (given, lang) = (self.given, self.server.lang);
        let reminded = ActiveModel {
            last_report_reminder_at: Set(Some(self.at)),
            ..Default::default()
        };
        if !self.claim(reminded, to_remind(self.at)).await? {
            return Ok(());
        }
        let message = said(
            lang,
            "y5_sanctionService_overdue_body",
            &[("target", self.target())],
        );
        let link = format!("/security/sanctions?sanction={}", given.id);
        let notice = Notice {
            guild_id: self.guild_id,
            user_id: &given.moderator_user_id,
            kind: &SANCTION_REPORT_OVERDUE,
            title: &said(lang, "y5_sanctionService_overdue_title", &[]),
            message: &message,
            severity: Severity::Error,
            link: Some(&link),
            actor_id: None,
            data: Some(json!({ "sanctionId": given.id })),
        };
        if let Err(error) = send(self.db, notice).await {
            tracing::error!(%error, sanction = given.id, "rappel de rapport non envoyé");
            let former = ActiveModel {
                last_report_reminder_at: Set(given.last_report_reminder_at),
                ..Default::default()
            };
            let claimed = Column::LastReportReminderAt.eq(self.at);
            self.claim(former, Condition::all().add(claimed)).await?;
        }
        Ok(())
    }

    /// Tells the managers, once.
    async fn escalate(&self) -> Result<(), DbErr> {
        let (db, given, lang) = (self.db, self.given, self.server.lang);
        let escalated = ActiveModel {
            manager_report_escalated_at: Set(Some(self.at)),
            ..Default::default()
        };
        let never = Condition::all().add(Column::ManagerReportEscalatedAt.is_null());
        if !self.claim(escalated, never).await? {
            return Ok(());
        }
        let moderator_id = given.moderator_user_id.as_str();
        let moderator = given.moderator_tag.as_deref().unwrap_or(moderator_id);
        let message = said(
            lang,
            "y5_sanctionService_missing_body",
            &[("moderator", moderator), ("target", self.target())],
        );
        let title = said(lang, "y5_sanctionService_missing_title", &[]);
        let link = format!("/members/{}", given.target_user_id);

        let mut is_told = false;
        for manager_id in self.managers().await? {
            let notice = Notice {
                guild_id: self.guild_id,
                user_id: &manager_id,
                kind: &SANCTION_REPORT_MISSING,
                title: &title,
                message: &message,
                severity: Severity::Error,
                link: Some(&link),
                actor_id: Some(moderator_id),
                data: None,
            };
            match send(db, notice).await {
                Ok(()) => is_told = true,
                Err(error) => {
                    tracing::warn!(%error, sanction = given.id, "rapport manquant non signalé");
                }
            }
        }
        if !is_told {
            let never = ActiveModel {
                manager_report_escalated_at: Set(None),
                ..Default::default()
            };
            let claimed = Column::ManagerReportEscalatedAt.eq(self.at);
            self.claim(never, Condition::all().add(claimed)).await?;
        }
        Ok(())
    }

    async fn managers(&self) -> Result<Vec<String>, DbErr> {
        let data_id = data_server_of(self.db, self.guild_id, staff::Entity).await;
        search!(staff::Entity =>
            GuildId eq data_id, UserId ne self.given.moderator_user_id.as_str(),
            Grade in (MANAGERS))
        .into_select()
        .select_only()
        .column(staff::Column::UserId)
        .into_tuple()
        .all(self.db)
        .await
    }

    /// Writes `change` if the sanction is still as `expected`: whether it was. The report
    /// may have come since, or the other bot been here first.
    async fn claim(&self, mut change: ActiveModel, expected: Condition) -> Result<bool, DbErr> {
        change.updated_at = Set(now());
        let done = Entity::update_many()
            .set(change)
            .filter(Column::Id.eq(self.given.id.as_str()))
            .filter(has_no_report())
            .filter(expected)
            .exec(self.db)
            .await?;
        Ok(done.rows_affected > 0)
    }
}

/// Not reminded for a day.
fn to_remind(at: NaiveDateTime) -> Condition {
    Condition::any()
        .add(Column::LastReportReminderAt.is_null())
        .add(Column::LastReportReminderAt.lte(at - REMINDED_EVERY))
}

fn has_no_report() -> Expr {
    let its_reports = report::Entity::find()
        .select_only()
        .column(report::Column::Id)
        .filter(
            Expr::col((report::Entity, report::Column::SanctionId)).equals((Entity, Column::Id)),
        )
        .into_query();
    Expr::not_exists(its_reports)
}
