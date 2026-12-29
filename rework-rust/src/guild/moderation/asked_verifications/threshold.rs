//! The warnings that ask a member to prove who they are, once they weigh enough.
// Bot: verificationWarnThresholdService.ts.
use runique::chrono::TimeDelta;
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{
    Wording, ask,
    delivery::{FallbackKind, Parcel, deliver},
    link_of,
};
use crate::{applied_sanctions::Person, bot_texts::said};
use base_database::db::now;
use base_discord::{
    members::sanctions::time_out,
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        post,
    },
    rights::reach::BotReach,
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_protection::security_verification::{
    Entity as Asked, VerificationLevel as Level, VerificationStatus,
};
use entities_sanctions::sanction::{self, SanctionType};
use entities_servers::guild::{self, VerificationLevel};
use entities_settings::dashboard_audit_log as log;
use guild_core::language;
use guild_discord_logs::event_channel;

/// The longest Discord allows.
pub const SILENCED_FOR: TimeDelta = TimeDelta::days(28);

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Setting {
    verification_enabled: bool,
    verification_warn_threshold: Option<i32>,
    verification_warn_auto_mode: String,
    verification_warn_reason: String,
    verification_log_channel_id: Option<String>,
    verification_level_command: VerificationLevel,
    warn_weighting_enabled: bool,
    warn_decay_days: Option<i32>,
    count_archived_in_warn_score: bool,
}

/// Called after each warning. A verification still pending isn't asked again.
pub(crate) async fn check(db: &ADb, guild_id: &str, data_id: &str, target: &Person) {
    if let Err(error) = ask_if_reached(db, guild_id, data_id, target).await {
        let user_id = &target.id;
        tracing::error!(
            ?error,
            guild_id,
            user_id,
            "seuil d'avertissements non vérifié"
        );
    }
}

async fn ask_if_reached(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    target: &Person,
) -> Result<(), Failure> {
    let setting: Option<Setting> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let Some(setting) = setting.filter(|setting| setting.verification_enabled) else {
        return Ok(());
    };
    let limit = i64::from(setting.verification_warn_threshold.unwrap_or(0));
    if limit == 0 {
        return Ok(());
    }
    let score = score_of(db, data_id, &target.id, &setting).await?;
    if score < limit {
        return Ok(());
    }
    let pending = search!(Asked =>
        GuildId eq guild_id, UserId eq target.id.as_str(),
        Status eq VerificationStatus::Pending, ExpiresAt gt now())
    .count(db)
    .await?;
    if pending > 0 {
        return Ok(());
    }

    let lang = language::spoken_on(db, guild_id).await;
    let threshold = limit.to_string();
    let reason = if setting.verification_warn_reason.is_empty() {
        let about = [("threshold", threshold.as_str())];
        said(lang, "x8_verifthreshold_default_reason", &about)
    } else {
        setting.verification_warn_reason.clone()
    };
    let reached = Reached {
        guild_id,
        target,
        reason: &reason,
        threshold: &threshold,
        score,
        lang,
    };
    if setting.verification_warn_auto_mode == "FULL_AUTO" {
        reached.ask_at_once(db, &setting).await
    } else {
        reached.tell_staff(db, &setting).await
    }
}

/// What the warnings of the member weigh, or how many they are; a reminder weighs
/// nothing.
async fn score_of(db: &ADb, data_id: &str, user_id: &str, setting: &Setting) -> Result<i64, DbErr> {
    let mut warnings = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId eq user_id, Kind eq SanctionType::Warn);
    if !setting.count_archived_in_warn_score {
        warnings = warnings.filter(sanction::Column::ArchivedAt.is_null());
    }
    if !setting.warn_weighting_enabled {
        let counted = warnings.filter(sanction::Column::Weight.gt(0)).count(db);
        return Ok(i64::try_from(counted.await?).unwrap_or(i64::MAX));
    }
    if let Some(days) = setting.warn_decay_days.filter(|days| *days != 0) {
        let since = now() - TimeDelta::days(i64::from(days));
        warnings = warnings.filter(sanction::Column::CreatedAt.gte(since));
    }
    let weights: Vec<i32> = warnings
        .into_select()
        .select_only()
        .column(sanction::Column::Weight)
        .into_tuple()
        .all(db)
        .await?;
    Ok(weights.into_iter().map(i64::from).sum())
}

struct Reached<'a> {
    guild_id: &'a str,
    target: &'a Person,
    reason: &'a str,
    threshold: &'a str,
    score: i64,
    lang: Lang,
}

impl Reached<'_> {
    /// Silences the member until they proved who they are, and sends them the link.
    async fn ask_at_once(&self, db: &ADb, setting: &Setting) -> Result<(), Failure> {
        let (guild_id, lang) = (self.guild_id, self.lang);
        let user_id = self.target.id.as_str();
        let level = setting.verification_level_command.db_value();
        let level = level.parse().unwrap_or(Level::High);
        let asked = ask(db, guild_id, user_id, level, None).await?;

        let about = [("threshold", self.threshold)];
        let why = said(lang, "x8_verifthreshold_timeout_reason", &about);
        let member = server::ask_member(guild_id, user_id).await?;
        let is_silenced = match &member {
            Some(member) => match silence(guild_id, member, &why).await {
                Ok(is_silenced) => is_silenced,
                Err(error) => {
                    tracing::warn!(?error, guild_id, user_id, "membre à vérifier non exclu");
                    false
                }
            },
            None => false,
        };

        let server = server::server(guild_id).await?;
        let Some(server) = (*server).as_ref() else {
            return Ok(());
        };
        let link = link_of(&asked);
        let Some(wording) = Wording::of(db, guild_id).await? else {
            return Ok(());
        };
        let parcel = Parcel {
            server,
            user: self.target,
            member: member.as_ref(),
            asked: &asked,
            reason: self.reason,
            lang,
        };
        let title = said(lang, "x8_verifthreshold_dm_reason", &[]);
        let delivered = deliver(db, &parcel, || {
            let reason = Some((title.clone(), self.reason.to_string()));
            wording.message(&server.name, &link, reason, lang)
        })
        .await;

        let brought = match &delivered.fallback {
            _ if delivered.in_private => "DM: Oui.".to_string(),
            Some(fallback) => {
                let kind = match fallback.kind {
                    FallbackKind::Thread => "thread privé",
                    FallbackKind::Ticket => "ticket",
                };
                let id = &fallback.channel_id;
                format!("DM: Non (MP fermés). Repli: {kind} <#{id}>.")
            }
            None => "DM: Non (MP fermés). Repli: aucun (échec de création).".to_string(),
        };
        let silenced = if is_silenced { "Oui" } else { "Non" };
        let action = "Vérification de sécurité auto (seuil warns)";
        let details = format!("Seuil atteint. Timeout: {silenced}. {brought}");
        self.note(db, action, details).await?;
        Ok(())
    }

    /// Lets the staff ask for it with a button the bot answers.
    async fn tell_staff(&self, db: &ADb, setting: &Setting) -> Result<(), Failure> {
        const ORANGE: u32 = 0xff_a5_00;

        let (guild_id, lang) = (self.guild_id, self.lang);
        let own = setting.verification_log_channel_id.as_deref();
        let channel =
            event_channel::channel_for(db, guild_id, "verification_warn_threshold", own).await?;
        let Some(channel_id) = channel else {
            tracing::warn!(
                guild_id,
                "seuil d'avertissements atteint, aucun salon où le dire"
            );
            return Ok(());
        };
        let user_id = self.target.id.as_str();
        let score = self.score.to_string();
        let about = [
            ("userId", user_id),
            ("warnCount", &score),
            ("threshold", self.threshold),
        ];
        let field = |key: &str| said(lang, key, &[]);
        let embed = Embed {
            title: field("x8_verifthreshold_title"),
            color: ORANGE,
            description: Some(said(lang, "x8_verifthreshold_desc", &about)),
            fields: vec![
                (
                    field("x8_verifthreshold_field_member"),
                    format!("{} (`{user_id}`)", self.target.tag),
                    true,
                ),
                (
                    field("x8_verifthreshold_field_warns"),
                    format!("{score} / {}", self.threshold),
                    true,
                ),
                (
                    field("x8_verifthreshold_field_reason"),
                    self.reason.to_string(),
                    false,
                ),
            ],
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        let ask = Button::new(
            Style::Danger,
            format!("verif_threshold_trigger:{user_id}"),
            field("x8_verifthreshold_button"),
        );
        let ask = Component::buttons(vec![ask.with_emoji("🔐")]);
        post(
            &channel_id,
            &Message::embed(embed).with_components(vec![ask]),
        )
        .await?;

        let details = format!(
            "Seuil {} atteint ({score} warns). Notification envoyée dans <#{channel_id}>.",
            self.threshold
        );
        self.note(db, "Notification staff - seuil warns", details)
            .await?;
        Ok(())
    }

    async fn note(&self, db: &ADb, action: &str, details: String) -> Result<(), DbErr> {
        log::ActiveModel {
            guild_id: Set(self.guild_id.to_string()),
            user: Set("Bot (automatique)".to_string()),
            action: Set(action.to_string()),
            context: Set(format!("{} ({})", self.target.tag, self.target.id)),
            module: Set("Vérification".to_string()),
            event_type: Set("Automatique".to_string()),
            details: Set(details),
            ..Default::default()
        }
        .insert(db)
        .await?;
        Ok(())
    }
}

/// Whether the member can no longer speak.
pub async fn silence(guild_id: &str, member: &Member, why: &str) -> Result<bool, Failure> {
    if !BotReach::on(guild_id).await?.may_time_out(member) {
        return Ok(false);
    }
    time_out(guild_id, member.id(), Some(now() + SILENCED_FOR), why).await?;
    Ok(true)
}
