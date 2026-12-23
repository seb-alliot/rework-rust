//! What the scripts of the page work from: the settings as they stand, the
//! templates, the saved settings, and what the forms offer to pick.
use runique::prelude::serde_json::{Value as Json, json};
use runique::prelude::*;

use super::saved::{Item, SavedSettings};
use super::templates::PRIZES_TO_SET;
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    translated_texts::{text, text_with, without_custom_emoji},
};

/// As the page writes it in `data-known`, for its scripts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    /// The settings of the server over those the bot has without them.
    pub config: Json,
    /// What a server has before it changes any: an answer of the bot is read
    /// over it.
    untouched: Json,
    /// The look and the texts of the bot, in the language of the server;
    /// `null` when the bot didn't say.
    pub of_the_bot: Json,
    labels: Labels,
    pub templates: Vec<Json>,
    pub presets: Vec<Json>,
    pub items: Vec<Choice>,
    pub roles: Vec<Choice>,
    pub channels: Vec<Choice>,
    sample: Sample,
    prizes_to_set: [&'static str; 2],
    /// The names proposed, `{n}` being the first number still free.
    template_name: String,
    settings_name: String,
}

/// What the bot writes itself in an announcement. Its own words are in the
/// language of the server; the dashboard's stand in until it says them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Labels {
    rewards_title: String,
    coins: String,
    xp: String,
    item: String,
    validation: String,
    bonus_roles_title: String,
    ends_in: String,
    /// `{n}` days, in short.
    days: String,
    /// In place of the number a contest gets once sent.
    sample_id: String,
}

/// The contest the preview makes up while it has no real one to show.
#[derive(Serialize)]
struct Sample {
    prize: String,
    description: String,
    winners: [String; 2],
    host: String,
    server: String,
    /// The name of a role Discord no longer lists.
    role: String,
}

/// The settings a server has before it changes any.
fn untouched() -> Json {
    json!({
        "managerRoleIds": [],
        "requiredRoleIds": [],
        "blockedRoleIds": [],
        "minAccountAgeDays": 0,
        "minMemberAgeDays": 0,
        "minLevel": 0,
        "blockLinkedAccounts": false,
        "bonusEntries": [],
        "clanBonusEnabled": true,
        "clanBonusWeight": 2,
        "showBonusRoles": true,
        "defaultChannelId": null,
        "embedColorActive": "#5865F2",
        "embedColorPending": "#FAA81A",
        "embedColorEnded": "#ED4245",
        "embedColorValidated": "#57F287",
        "thumbnailUrl": null,
        "imageUrl": null,
        "joinButtonStyle": "PRIMARY",
        "titleTemplate": "",
        "descriptionTemplate": "",
        "footerTemplate": "",
        "joinButtonLabel": "",
        "joinButtonEmoji": "",
        "announceWinnersTemplate": "",
        "announceNoWinnerTemplate": "",
        "joinReplyTemplate": "",
        "leaveReplyTemplate": "",
        "deniedBlockedTemplate": "",
        "deniedRequiredTemplate": "",
        "deniedAccountAgeTemplate": "",
        "deniedMemberAgeTemplate": "",
        "deniedLevelTemplate": "",
        "deniedLinkedTemplate": "",
    })
}

/// The answer of the bot over what it has without settings: a key it leaves
/// out keeps the bot's.
fn merged(saved: &SavedSettings) -> Json {
    let mut config = untouched();
    let (Some(fields), Some(written)) = (config.as_object_mut(), saved.config.as_object()) else {
        return config;
    };
    for part in [saved.defaults.as_object(), Some(written)]
        .into_iter()
        .flatten()
    {
        fields.extend(part.iter().map(|(key, value)| (key.clone(), value.clone())));
    }
    if !written.get("bonusEntries").is_some_and(Json::is_array) {
        fields.insert("bonusEntries".to_string(), json!([]));
    }
    config
}

pub struct From {
    pub saved: Option<SavedSettings>,
    pub templates: Vec<Json>,
    pub presets: Vec<Json>,
    pub items: Vec<Item>,
    pub roles: Vec<Choice>,
    pub channels: Vec<Choice>,
    pub host: String,
    pub server: String,
}

impl Known {
    pub fn of(from: From) -> Self {
        let saved = from.saved.unwrap_or(SavedSettings {
            config: Json::Null,
            defaults: Json::Null,
            labels: Json::Null,
        });
        let said = |key: &str, otherwise: &str| {
            saved.labels[key]
                .as_str()
                .map_or_else(|| text(otherwise), str::to_string)
        };
        Self {
            config: merged(&saved),
            untouched: untouched(),
            labels: Labels {
                rewards_title: said("rewardsTitle", "giv_preview_rewards"),
                coins: said("coins", "giv_preview_coins"),
                xp: said("xp", "giv_preview_xp"),
                item: said("item", "giv_preview_item"),
                validation: said("validation", "giv_preview_validation"),
                bonus_roles_title: said("bonusRolesTitle", "giv_preview_bonus_roles"),
                ends_in: text("giv_preview_ends_in"),
                days: text("age_days"),
                sample_id: text("giv_preview_sample_id"),
            },
            of_the_bot: if saved.defaults.is_object() {
                saved.defaults
            } else {
                Json::Null
            },
            templates: from.templates,
            presets: from.presets,
            items: from
                .items
                .into_iter()
                .map(|item| Choice {
                    name: match item.emoji.as_deref().filter(|emoji| !emoji.is_empty()) {
                        Some(emoji) => format!("{} {}", without_custom_emoji(emoji), item.name),
                        None => item.name,
                    },
                    id: item.id,
                })
                .collect(),
            roles: from.roles,
            channels: from.channels,
            sample: Sample {
                prize: text("giv_preview_sample_prize"),
                description: text("giv_preview_sample_description"),
                winners: [
                    text("giv_preview_sample_winner_a"),
                    text("giv_preview_sample_winner_b"),
                ],
                host: from.host,
                server: from.server,
                role: text("giv_preview_role_fallback"),
            },
            prizes_to_set: PRIZES_TO_SET,
            template_name: text_with("giv_tpl_name_default", &[("n", "{n}")]),
            settings_name: text_with("giv_cfg_preset_default", &[("n", "{n}")]),
        }
    }
}

/// What the scripts say themselves. `{name}` is left for them to replace.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    launch_failed: String,
    template_failed: String,
    settings_failed: String,
    name_taken: String,
    saved_not_deleted: String,
    applies: String,
    applies_what: String,
    applies_label: String,
    applies_backup: String,
    deletes_saved: String,
    deletes_saved_what: String,
    /// The prize a template made from saved settings waits with.
    prize_to_set: String,
}

impl Said {
    pub fn all() -> Self {
        let named = [("name", "{name}")];
        Self {
            launch_failed: text("e8_giveaways_error_create"),
            template_failed: text("giv_tpl_error_save"),
            settings_failed: text("giv_cfg_error_save"),
            name_taken: text("giv_cfg_preset_error_name"),
            saved_not_deleted: text("giv_cfg_preset_error_delete"),
            applies: text_with("giv_cfg_preset_confirm_apply_title", &named),
            applies_what: text("giv_cfg_preset_confirm_apply_desc"),
            applies_label: text("giv_cfg_preset_apply"),
            applies_backup: text_with("giv_cfg_preset_confirm_apply_backup", &named),
            deletes_saved: text("giv_cfg_preset_confirm_delete_title"),
            deletes_saved_what: text("giv_cfg_preset_confirm_delete_desc"),
            prize_to_set: text("giv_tpl_config_prize"),
        }
    }
}
