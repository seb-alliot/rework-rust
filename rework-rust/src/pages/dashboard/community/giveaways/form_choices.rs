//! What the forms of the contests offer to pick: the words a text takes, the
//! kinds of condition, the usual durations, the styles of the button.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

#[derive(Serialize)]
pub struct Named {
    id: &'static str,
    label: String,
}

/// A word a text takes, replaced when the announcement is written.
#[derive(Clone, Serialize)]
pub struct Mark {
    token: &'static str,
    label: String,
}

/// The words each kind of text takes.
#[derive(Serialize)]
pub struct Marks {
    common: Vec<Mark>,
    /// The body of the announcement also takes its blocks.
    body: Vec<Mark>,
    /// The announcement of the winners names them.
    winners: Vec<Mark>,
    /// A refusal leaves before the contest is known: neither prize nor end.
    refusal: Vec<Mark>,
}

/// A duration offered in one click.
#[derive(Serialize)]
pub struct Quick {
    label: String,
    value: u32,
    unit: &'static str,
}

#[derive(Serialize)]
pub struct Choices {
    marks: Marks,
    condition_types: Vec<Named>,
    periods: Vec<Named>,
    button_styles: Vec<Named>,
    quick: Vec<Quick>,
}

const COMMON: [(&str, &str); 8] = [
    ("{prize}", "giv_macro_prize"),
    ("{winnerCount}", "giv_macro_winner_count"),
    ("{participants}", "giv_macro_participants"),
    ("{host}", "giv_macro_host"),
    ("{server}", "giv_macro_server"),
    ("{id}", "giv_macro_id"),
    ("{endsAt}", "giv_macro_ends_at"),
    ("{endsRelative}", "giv_macro_ends_relative"),
];
const BLOCKS: [(&str, &str); 3] = [
    ("{description}", "giv_macro_description"),
    ("{bonus}", "giv_macro_bonus"),
    ("{bonusRoles}", "giv_macro_bonus_roles"),
];
const WINNERS: [(&str, &str); 1] = [("{winners}", "giv_macro_winners")];
const REFUSAL: [(&str, &str); 4] = [
    ("{minAccountAgeDays}", "giv_macro_min_account_age"),
    ("{minMemberAgeDays}", "giv_macro_min_member_age"),
    ("{minLevel}", "giv_macro_min_level"),
    ("{server}", "giv_macro_server"),
];

/// The kinds of condition, in the order the bot lists them.
const CONDITION_TYPES: [(&str, &str); 20] = [
    ("roles_all", "giv_cond_type_roles_all"),
    ("roles_any", "giv_cond_type_roles_any"),
    ("roles_none", "giv_cond_type_roles_none"),
    ("account_age", "giv_cond_type_account_age"),
    ("member_age", "giv_cond_type_member_age"),
    ("booster", "giv_cond_type_booster"),
    ("avatar", "giv_cond_type_avatar"),
    ("banner", "giv_cond_type_banner"),
    ("server_tag", "giv_cond_type_server_tag"),
    ("topgg_vote", "giv_cond_type_topgg_vote"),
    ("nickname_contains", "giv_cond_type_nickname_contains"),
    ("status_contains", "giv_cond_type_status_contains"),
    ("messages", "giv_cond_type_messages"),
    ("voice_minutes", "giv_cond_type_voice_minutes"),
    ("invites", "giv_cond_type_invites"),
    ("level", "giv_cond_type_level"),
    ("xp", "giv_cond_type_xp"),
    ("coins", "giv_cond_type_coins"),
    ("reputation", "giv_cond_type_reputation"),
    ("in_guild", "giv_cond_type_in_guild"),
];
const PERIODS: [(&str, &str); 4] = [
    ("total", "giv_cond_period_total"),
    ("7d", "giv_cond_period_7d"),
    ("30d", "giv_cond_period_30d"),
    ("since_start", "giv_cond_period_since_start"),
];
const BUTTON_STYLES: [(&str, &str); 4] = [
    ("PRIMARY", "giv_cfg_button_style_primary"),
    ("SECONDARY", "giv_cfg_button_style_secondary"),
    ("SUCCESS", "giv_cfg_button_style_success"),
    ("DANGER", "giv_cfg_button_style_danger"),
];
const QUICK: [(&str, u32, &str); 6] = [
    ("e8_giveaways_preset_30m", 30, "minutes"),
    ("e8_giveaways_preset_1h", 1, "hours"),
    ("e8_giveaways_preset_12h", 12, "hours"),
    ("e8_giveaways_preset_1d", 1, "days"),
    ("e8_giveaways_preset_3d", 3, "days"),
    ("e8_giveaways_preset_7d", 7, "days"),
];

fn placeholder_marks(of: &[(&'static str, &str)]) -> Vec<Mark> {
    of.iter()
        .map(|&(token, label)| Mark {
            token,
            label: text(label),
        })
        .collect()
}

fn named(of: &[(&'static str, &str)]) -> Vec<Named> {
    of.iter()
        .map(|&(id, label)| Named {
            id,
            label: text(label),
        })
        .collect()
}

impl Choices {
    pub fn all() -> Self {
        let common = placeholder_marks(&COMMON);
        Self {
            marks: Marks {
                body: [placeholder_marks(&BLOCKS), common.clone()].concat(),
                winners: [placeholder_marks(&WINNERS), common.clone()].concat(),
                refusal: placeholder_marks(&REFUSAL),
                common,
            },
            condition_types: named(&CONDITION_TYPES),
            periods: named(&PERIODS),
            button_styles: named(&BUTTON_STYLES),
            quick: QUICK
                .iter()
                .map(|&(label, value, unit)| Quick {
                    label: text(label),
                    value,
                    unit,
                })
                .collect(),
        }
    }
}
