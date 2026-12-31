//! The steps, by group.
use std::borrow::Cow;

use runique::{prelude::*, translation::t};

use super::Settings;

#[derive(Serialize)]
pub struct Step<'a> {
    pub key: &'static str,
    /// The order of the groups is the advised one.
    pub group: &'static str,
    pub label: Cow<'static, str>,
    /// What the server gains: without it, a box to tick is a chore.
    pub why: Cow<'static, str>,
    pub done: bool,
    pub href: &'static str,
    /// What precisely is missing, when it isn't plain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Cow<'a, str>>,
}

impl Step<'_> {
    fn new(key: &'static str, group: &'static str, done: bool, href: &'static str) -> Self {
        Self {
            key,
            group,
            label: Cow::Borrowed(""),
            why: Cow::Borrowed(""),
            done,
            href,
            detail: None,
        }
    }

    fn with_texts(mut self, label: Cow<'static, str>, why: Cow<'static, str>) -> Self {
        self.label = label;
        self.why = why;
        self
    }
}

pub(super) fn essential_steps(settings: &Settings) -> Vec<Step<'_>> {
    vec![
        // Always done, on purpose: a progress that starts at one is finished
        // more often. The server is only recorded once the bot is on it.
        Step::new("installed", "essentiel", true, "/").with_texts(
            t("bot.y4_setupJourney_installed_label"),
            t("bot.y4_setupJourney_installed_why"),
        ),
        Step::new(
            "logs",
            "essentiel",
            is_set(&settings.log_channel_id),
            "/logs/settings",
        )
        .with_texts(t("bot.setup_step_logs_label"), t("bot.setup_step_logs_why")),
        Step::new(
            "moderator-role",
            "essentiel",
            is_set(&settings.moderator_role_id),
            "/security/sanctions/settings",
        )
        .with_texts(
            t("bot.setup_step_moderator_role_label"),
            t("bot.setup_step_moderator_role_why"),
        ),
        // It has a default: recalled so that nobody finds the offset later.
        Step {
            detail: Some(Cow::Borrowed(settings.timezone.as_str())),
            ..Step::new(
                "timezone",
                "essentiel",
                is_filled(Some(settings.timezone.as_str())),
                "/management",
            )
            .with_texts(
                t("bot.setup_step_timezone_label"),
                t("bot.setup_step_timezone_why"),
            )
        },
    ]
}

pub(super) fn moderation_steps(
    settings: &Settings,
    enabled: impl Fn(&str) -> bool,
) -> [Step<'static>; 3] {
    [
        Step::new(
            "regulation",
            "moderation",
            is_set(&settings.regulation_channel_id),
            "/regulation",
        )
        .with_texts(
            t("bot.setup_step_regulation_label"),
            t("bot.setup_step_regulation_why"),
        ),
        Step::new(
            "security",
            "moderation",
            enabled("automod") && enabled("raid_protection"),
            "/security/quick-setup",
        )
        .with_texts(
            t("bot.setup_step_security_label"),
            t("bot.y4_setupJourney_security_why"),
        ),
        Step::new(
            "sanction-alerts",
            "moderation",
            is_set(&settings.sanction_alert_channel_id),
            "/security/sanctions/settings",
        )
        .with_texts(
            t("bot.setup_step_sanction_alerts_label"),
            t("bot.setup_step_sanction_alerts_why"),
        ),
    ]
}

pub(super) fn engagement_steps(
    settings: &Settings,
    enabled: impl Fn(&str) -> bool,
    welcomes: bool,
) -> [Step<'static>; 3] {
    let missing: Vec<Cow<str>> = [
        (
            &settings.ticket_category_id,
            t("bot.y4_setupJourney_detail_category"),
        ),
        (
            &settings.ticket_staff_role_id,
            t("bot.y4_setupJourney_detail_staff_role"),
        ),
        (
            &settings.ticket_channel_id,
            t("bot.y4_setupJourney_detail_panel_channel"),
        ),
    ]
    .into_iter()
    .filter(|(value, _)| !is_set(value))
    .map(|(_, name)| name)
    .collect();

    [
        Step {
            detail: (!missing.is_empty()).then(|| Cow::Owned(missing.join(", "))),
            ..Step::new(
                "tickets",
                "engagement",
                enabled("tickets") && missing.is_empty(),
                "/tickets/config",
            )
            .with_texts(
                t("bot.setup_step_tickets_label"),
                t("bot.setup_step_tickets_why"),
            )
        },
        Step::new(
            "ticket-quotas",
            "engagement",
            settings.ticket_quota_open_enabled,
            "/tickets/config",
        )
        .with_texts(
            t("bot.setup_step_ticket_quotas_label"),
            t("bot.setup_step_ticket_quotas_why"),
        ),
        // The message leaves from the welcome's own channel, not the
        // announcements' one.
        Step::new(
            "welcome",
            "engagement",
            enabled("welcome_goodbye") && welcomes,
            "/announcement/welcome",
        )
        .with_texts(
            t("bot.setup_step_welcome_label"),
            t("bot.setup_step_welcome_why"),
        ),
    ]
}

fn is_set(setting: &Option<String>) -> bool {
    is_filled(setting.as_deref())
}

/// Holds a value that can be used.
pub(super) fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}
