//! What is on, closed or still to set, and the language and time of the bot.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Section,
    answer::Feature,
    feature_groups::{self, Group},
    saved_settings::SavedSettings,
};
use pages_core::dashboard::{
    layout::page_frame::ModuleState,
    shared::{
        forms::form_choices::SelectOption,
        page::page_links::link_to,
        writing::translated_texts::{percent, text, text_with},
    },
};

const LANGUAGES: [(&str, &str); 2] = [("fr", "home_botlanguage_fr"), ("en", "home_botlanguage_en")];

#[derive(Serialize)]
pub struct Overview {
    figures: Vec<Figure>,
    /// The channels nobody chose yet.
    missing: Option<String>,
    channels_page: String,
    groups: Vec<Group<Row>>,
    language: Language,
    timezone: TimeZone,
}

#[derive(Serialize)]
struct Figure {
    label: String,
    value: String,
    icon: &'static str,
    tone: &'static str,
    href: String,
}

#[derive(Serialize)]
struct Row {
    name: String,
    is_on: bool,
    is_restricted: bool,
}

#[derive(Serialize)]
pub struct Language {
    description: String,
    options: Vec<SelectOption>,
}

#[derive(Serialize)]
pub struct TimeZone {
    description: String,
    options: Vec<SelectOption>,
}

impl Overview {
    pub fn of(
        guild_id: &str,
        features: &[Feature],
        modules: &[ModuleState],
        saved: &SavedSettings,
    ) -> Self {
        let watched = [
            ("mgmt_chan_logs", &saved.log_channel),
            ("mgmt_chan_regulation", &saved.regulation_channel),
            ("mgmt_chan_meeting_announcements", &saved.meeting_channel),
            ("mgmt_chan_digest", &saved.digest_channel),
        ];
        let missing: Vec<_> = watched
            .iter()
            .filter(|(_, channel)| channel.is_none())
            .map(|(name, _)| text(name))
            .collect();
        let health = 100 * (watched.len() - missing.len()) / watched.len();
        let optional: Vec<_> = modules.iter().filter(|module| !module.is_fixed).collect();
        let on = optional.iter().filter(|module| module.is_on()).count();
        let restricted = features.iter().filter(|f| is_restricted(f)).count();
        let channels_page = Section::Salons.address(guild_id);
        Self {
            figures: vec![
                Figure {
                    label: text("mgmt_active_modules"),
                    value: format!("{on} / {}", optional.len()),
                    icon: "package",
                    tone: "primary",
                    href: link_to(guild_id, "/modules"),
                },
                Figure {
                    label: text("mgmt_restricted_modules"),
                    value: format!("{restricted} / {}", features.len()),
                    icon: "shield",
                    tone: "neutral",
                    href: Section::Acces.address(guild_id),
                },
                Figure {
                    label: text("mgmt_health_score"),
                    value: percent(health as f64, 0),
                    icon: "activity",
                    tone: match health {
                        80.. => "success",
                        50.. => "warning",
                        _ => "danger",
                    },
                    href: channels_page.clone(),
                },
            ],
            missing: (!missing.is_empty()).then(|| {
                format!(
                    "{} {} {}",
                    text_with("mgmt_missing_channels", &[("list", &missing.join(", "))]),
                    text_with(
                        "cns_bc_ok_quote",
                        &[("text", &text("mgmt_tab_channels_roles"))]
                    ),
                    text("mgmt_to_configure"),
                )
            }),
            channels_page,
            groups: feature_groups::grouped(features, modules, "", |feature| Row {
                name: feature_groups::title_of(feature, modules),
                is_on: feature_groups::is_on(feature, modules),
                is_restricted: is_restricted(feature),
            }),
            language: Language::of(saved),
            timezone: TimeZone::of(saved),
        }
    }
}

fn is_restricted(feature: &Feature) -> bool {
    !feature.role_access_by_role.is_empty()
}

impl Language {
    pub fn of(saved: &SavedSettings) -> Self {
        let detected = LANGUAGES
            .iter()
            .find(|(code, _)| saved.discord_language == Some(code))
            .map(|(_, name)| text(name));
        let picked = saved.language.as_deref();
        let automatic = SelectOption {
            value: String::new(),
            label: match &detected {
                Some(name) => text_with("server_locale_option_auto", &[("lang", name)]),
                None => text("server_locale_option_auto_plain"),
            },
            picked: picked.is_none(),
        };
        Self {
            description: match (picked, &detected) {
                (Some(_), _) => text("server_locale_language_manual_desc"),
                (None, Some(name)) => {
                    text_with("server_locale_language_auto_desc", &[("lang", name)])
                }
                (None, None) => text("server_locale_language_auto_none_desc"),
            },
            options: std::iter::once(automatic)
                .chain(
                    LANGUAGES
                        .iter()
                        .map(|(code, name)| SelectOption::of(code, name, picked == Some(code))),
                )
                .collect(),
        }
    }
}

impl TimeZone {
    pub fn of(saved: &SavedSettings) -> Self {
        Self {
            description: match saved.timezone.parse::<Tz>() {
                Ok(zone) => {
                    let time = Utc::now().with_timezone(&zone).format("%H:%M").to_string();
                    text_with("server_locale_timezone_desc", &[("time", &time)])
                }
                Err(_) => text("home_timezone_hint"),
            },
            options: saved
                .timezones
                .iter()
                .map(|zone| SelectOption {
                    label: zone.replace('_', " "),
                    picked: *zone == saved.timezone,
                    value: zone.clone(),
                })
                .collect(),
        }
    }
}
