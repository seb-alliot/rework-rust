//! `/protection status`: every protection of the server at once.
use runique::prelude::{DbErr, NaiveDateTime};

use super::{Asked, mark, shown_date};
use crate::{lockdown::closed_ids, settings};
use base_database::{data_server::data_server_of, db::now};
use base_discord::requests::messages::Embed;
use base_writing::format::iso_date;
use discord_shared::{checks::failures::Failed, screens::panels::PRIMARY};
use entities_protection::{member_report, raid_protection_config::Model};
use guild_raid_protection::settings::report_stats;

/// An identifier as the bot always wrote it, `null` when nothing was chosen.
fn or_null(id: Option<&String>) -> &str {
    id.map_or("null", String::as_str)
}

impl Asked<'_> {
    pub async fn status(&self) -> Result<Embed, Failed> {
        let db = &self.call.engine.db;
        let settings = settings::read(db, self.guild_id).await?;
        let closed = closed_ids(db, self.guild_id).await?.len();
        let settings = settings.as_ref();
        let off = self.said("off", &[]);
        // What a protection says when it is on.
        let shown = |is_on: fn(&Model) -> bool, say: &dyn Fn(&Model) -> String| {
            let settings = settings.filter(|settings| is_on(settings));
            settings.map_or_else(|| off.clone(), say)
        };

        let raid_mode = settings.filter(|settings| settings.raid_mode_active);
        let raid_mode = match raid_mode {
            Some(settings) => self.raid_mode(settings),
            None => self.said("status_inactive", &[]),
        };
        let lockdown = match closed {
            0 => self.said("status_no_locked", &[]),
            count => self.said("status_locked_count", &[("count", &count.to_string())]),
        };
        let reports = match settings.filter(|settings| settings.reports_enabled) {
            Some(settings) => self.reports(settings).await?,
            None => off.clone(),
        };
        // Vision is on until the server says otherwise.
        let vision = match settings {
            Some(settings) if !settings.vision_enabled => off.clone(),
            _ => {
                let sanction = settings.map_or("TIMEOUT", |saved| saved.vision_sanction.as_str());
                self.is_on("status_vision", &[("sanction", sanction)])
            }
        };
        let join_lock = shown(|saved| saved.join_lock_enabled, &|saved| {
            self.lock(saved.join_lock_until)
        });
        let dm_lock = shown(|saved| saved.dm_lock_enabled, &|saved| {
            self.lock(saved.dm_lock_until)
        });
        let named = |name: &str, value: String| (name.to_string(), value, false);
        Ok(Embed {
            title: self.said("status_title", &[]),
            color: PRIMARY,
            fields: vec![
                named(
                    "🔐 Captcha",
                    shown(|saved| saved.captcha_enabled, &|saved| self.captcha(saved)),
                ),
                named(
                    "🚨 Anti-raid",
                    shown(|saved| saved.anti_raid_enabled, &|saved| {
                        self.anti_raid(saved)
                    }),
                ),
                named("⚡ Raid mode", raid_mode),
                named("🔒 Join lock", join_lock),
                named("🔒 Lockdown", lockdown),
                named("✉️ DM lock", dm_lock),
                (self.said("status_reports_field", &[]), reports, false),
                named(
                    "🏷️ Tag role",
                    shown(|saved| saved.tag_role_enabled, &|saved| {
                        let role = format!("<@&{}>", or_null(saved.tag_role_id.as_ref()));
                        self.is_on("status_tagrole", &[("role", &role)])
                    }),
                ),
                named(
                    "🎣 Anti-scam",
                    shown(|saved| saved.scam_filter_enabled, &|saved| {
                        self.is_on("status_scam", &[("action", &saved.scam_filter_action)])
                    }),
                ),
                named("🔍 Kotbo Vision", vision),
                (
                    self.said("status_invites_field", &[]),
                    shown(|saved| saved.invite_guard_enabled, &|saved| {
                        self.invites(saved)
                    }),
                    false,
                ),
            ],
            timestamp: iso_date(&now()),
            ..Embed::default()
        })
    }

    /// `prot_{what}`, which begins by saying it is on.
    fn is_on(&self, what: &str, values: &[(&str, &str)]) -> String {
        let on = self.said("on", &[]);
        let mut all = vec![("on", on.as_str())];
        all.extend_from_slice(values);
        self.said(what, &all)
    }

    fn captcha(&self, settings: &Model) -> String {
        let channel = format!("<#{}>", or_null(settings.captcha_channel_id.as_ref()));
        let minutes = settings.captcha_timeout_minutes.to_string();
        let attempts = settings.captcha_max_attempts.to_string();
        let values = [
            ("channel", channel.as_str()),
            ("minutes", minutes.as_str()),
            ("attempts", attempts.as_str()),
            ("action", settings.captcha_fail_action.as_str()),
        ];
        self.is_on("status_captcha", &values)
    }

    fn anti_raid(&self, settings: &Model) -> String {
        let threshold = settings.anti_raid_join_threshold.to_string();
        let window = settings.anti_raid_join_window_sec.to_string();
        let values = [
            ("threshold", threshold.as_str()),
            ("window", window.as_str()),
            ("action", settings.anti_raid_action.as_str()),
        ];
        self.is_on("status_antiraid", &values)
    }

    fn raid_mode(&self, settings: &Model) -> String {
        let since = settings.raid_mode_activated_at.unwrap_or_else(now);
        let since = shown_date(since, 'R');
        let mode = if settings.raid_mode_manual {
            self.said("status_mode_manual", &[])
        } else {
            self.said("status_mode_auto", &[])
        };
        let values = [("since", since.as_str()), ("mode", mode.as_str())];
        self.said("status_raidmode_active", &values)
    }

    fn lock(&self, until: Option<NaiveDateTime>) -> String {
        let until = match until {
            Some(until) => self.said("status_until", &[("date", &shown_date(until, 'f'))]),
            None => self.said("status_permanent", &[]),
        };
        format!("{}{until}", self.said("on", &[]))
    }

    async fn reports(&self, settings: &Model) -> Result<String, DbErr> {
        let db = &self.call.engine.db;
        let data_id = data_server_of(db, self.guild_id, member_report::Entity).await;
        let stats = report_stats(db, &data_id).await?;
        let channel = format!("<#{}>", or_null(settings.reports_channel_id.as_ref()));
        let shown = self.is_on("status_reports", &[("channel", &channel)]);
        let (pending, resolved) = (stats.pending.to_string(), stats.resolved.to_string());
        let values = [
            ("pending", pending.as_str()),
            ("resolved", resolved.as_str()),
        ];
        Ok(shown + &self.said("status_reports_stats", &values))
    }

    fn invites(&self, settings: &Model) -> String {
        let mut shown = self.said("on", &[]);
        if settings.invite_emergency_enabled {
            shown += &self.said("status_invites_emergency", &[]);
        }
        let threshold = settings.invite_spam_threshold.to_string();
        let window = settings.invite_spam_window_sec.to_string();
        let values = [
            ("single", mark(settings.invite_require_unitary)),
            ("validation", mark(settings.invite_validation_enabled)),
            ("threshold", threshold.as_str()),
            ("window", window.as_str()),
        ];
        shown + &self.said("status_invites", &values)
    }
}
