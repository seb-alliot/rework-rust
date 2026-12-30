//! What was chosen in a menu or written in a form, and about whom, in plain words.
use runique::translation::Lang;

use discord_shared::language::said;
use guild_temp_voice::{acting::StaffRight, rights::Visibility, writing::WriteMode};

use crate::{
    clicks::asked::{Asked, How},
    panel::menus::chosen_rights,
    texts::panel,
};

/// The choices of the menu of one's own settings.
const OWN_SETTINGS: [&str; 3] = ["save", "apply", "forget"];

#[derive(Default)]
pub struct Choice {
    pub value: Option<String>,
    pub target: Option<String>,
}

impl Choice {
    pub fn of(asked: &Asked<'_>, lang: Lang) -> Self {
        let named = named_member(asked).map(|id| format!("<@{id}>"));
        let value = match asked.how {
            How::Button => None,
            How::Form => Some(asked.text.to_string()).filter(|text| !text.is_empty()),
            How::Menu => {
                let value = value_of(asked, lang);
                if value.is_none() && !asked.values.is_empty() {
                    return Self {
                        value,
                        target: Some(mentions(asked.values)),
                    };
                }
                value
            }
        };
        Self {
            value,
            target: named,
        }
    }
}

/// `None` for a menu of members.
fn value_of(asked: &Asked<'_>, lang: Lang) -> Option<String> {
    let chosen = asked.chosen();
    Some(match asked.action {
        "mode_select" => match WriteMode::chosen(chosen) {
            Some(mode) => mode.label(lang),
            None => panel(lang, "mode_inherit_label"),
        },
        "visibility_select" => Visibility::named(chosen).unwrap_or_default().label(lang),
        "saved_select" if OWN_SETTINGS.contains(&chosen) => panel(lang, &format!("saved_{chosen}")),
        "saved_select" => chosen.to_string(),
        "reglages_mod" if asked.values.is_empty() => said(lang, "log_tempvoice_no_mod_action"),
        "reglages_mod" => titles(chosen_rights(asked.values).into_iter(), lang),
        "m_ecrire" => {
            let choice = match chosen {
                "allow" | "deny" => chosen,
                _ => "follow",
            };
            panel(lang, &format!("chat_exception_{choice}"))
        }
        "reserve_select" if chosen.is_empty() => said(lang, "log_tempvoice_no_role"),
        "reserve_select" => format!("<@&{chosen}>"),
        _ => return None,
    })
}

pub fn titles(rights: impl Iterator<Item = StaffRight>, lang: Lang) -> String {
    let titles: Vec<String> = rights.map(|right| right.title(lang)).collect();
    titles.join(", ")
}

pub fn mentions(member_ids: &[String]) -> String {
    let mentions: Vec<String> = member_ids.iter().map(|id| format!("<@{id}>")).collect();
    mentions.join(", ")
}

/// The member the name of the component carries.
fn named_member<'a>(asked: &Asked<'a>) -> Option<&'a str> {
    let id = asked.member_id?;
    id.bytes().all(|byte| byte.is_ascii_digit()).then_some(id)
}

/// Who the click is about: that member, or the one chosen in a menu of a former panel.
pub fn target<'a>(asked: &Asked<'a>) -> Option<&'a str> {
    named_member(asked).or_else(|| {
        let is_about_them = matches!(
            asked.action,
            "transfer_select" | "trust_select" | "kick_select" | "ban_select"
        );
        Some(asked.chosen()).filter(|id| is_about_them && !id.is_empty())
    })
}
