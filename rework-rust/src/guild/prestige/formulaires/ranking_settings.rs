//! The settings of the ranking, saved a part at a time: `POST /dashboard/{guild_id}/prestige/`
//! `{gains,echelle,annonces}`, `…/annonces/place` and `…/echelle/switches`.
//! `PATCH /api/dashboard/guilds/{guild_id}/ranked/config` takes them all;
//! `guild::prestige::change_settings` writes them, and draws the ladder again.
use std::ops::RangeInclusive;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::{cut_text, number};
use entities_progression::ranked_config::{self, ActiveModel};
use form_shared::{
    camel_case, leave_labels_to_page, sent_in_camel_case,
    settings_parts::{decimal, field_text, whole_number_field},
};

/// Discord refuses longer messages.
const LONGEST_MESSAGE: usize = 1800;
const HIGHEST_DAILY_CAP: i32 = 1_000_000;

/// The settings the page shows in percent, by the names it sends: 0.05 is 5.
pub const SHOWN_IN_PERCENT: [&str; 3] =
    ["streakBonusPerDay", "streakMaxBonus", "decayPercentPerDay"];

const DAILY_CAP: &str = "daily_rp_cap";
const BASE_RP: &str = "ladder_base_rp";
const FLOOR: &str = "decay_floor_tier_key";
const CHANNEL: &str = "announce_channel_id";
/// Each message, and the text used without one.
const MESSAGES: [(&str, &str); 2] = [
    (
        "announce_promotion_message",
        "prg_message_default_promotion",
    ),
    ("announce_demotion_message", "prg_message_default_demotion"),
];

/// Any number: its limits.
const DECIMALS: [(&str, f64, f64); 2] = [("rp_per_xp", 0.0, 10.0), ("ladder_exponent", 1.0, 2.5)];
/// Whole numbers, those in percent too: their limits.
const WHOLE_NUMBERS: [(&str, i64, Option<i64>); 14] = [
    ("reaction_rp", 0, Some(100)),
    ("reaction_daily_cap", 0, Some(500)),
    (DAILY_CAP, 0, None),
    ("streak_bonus_per_day", 0, Some(100)),
    ("streak_max_bonus", 0, Some(500)),
    ("streak_grace_days", 0, Some(7)),
    ("streak_weekly_freezes", 0, Some(7)),
    ("streak_max_freezes", 0, Some(14)),
    ("ladder_tier_count", 2, Some(30)),
    (BASE_RP, 10, Some(5_000)),
    ("ladder_divisions", 1, Some(5)),
    ("decay_grace_days", 0, Some(60)),
    ("decay_rp_per_day", 0, Some(10_000)),
    ("decay_percent_per_day", 0, Some(50)),
];
/// Each switch, and the text that names it for a screen reader when Runique draws it.
const SWITCHES: [(&str, &str); 7] = [
    ("streak_enabled", "prg_field_streak_enabled"),
    ("decay_enabled", "prg_field_decay_enabled"),
    ("tier_roles_enabled", "prg_field_tier_roles_enabled"),
    ("tier_roles_exclusive", "prg_field_tier_roles_exclusive"),
    ("announce_promotions", "prg_field_announce_promotions"),
    ("announce_demotions", "prg_field_announce_demotions"),
    ("global_leaderboard", "prg_field_global"),
];

/// A part of the settings, saved alone.
pub struct Part {
    /// The name of its form.
    pub name: &'static str,
    columns: &'static [&'static str],
}

#[form(
    schema = ranked_config,
    fields = [
        rp_per_xp, reaction_rp, reaction_daily_cap, daily_rp_cap, streak_enabled,
        streak_bonus_per_day, streak_max_bonus, streak_grace_days, streak_weekly_freezes,
        streak_max_freezes, ladder_tier_count, ladder_base_rp, ladder_exponent,
        ladder_divisions, decay_enabled, decay_grace_days, decay_rp_per_day,
        decay_percent_per_day, decay_floor_tier_key, tier_roles_enabled, tier_roles_exclusive,
        announce_channel_id, announce_promotions, announce_demotions,
        announce_promotion_message, announce_demotion_message, global_leaderboard
    ]
)]
pub struct RankingSettings;

impl RankingSettings {
    /// What earns points, and what a streak of active days adds.
    pub const GAINS: Part = Part {
        name: "gains",
        columns: &[
            "rp_per_xp",
            "reaction_rp",
            "reaction_daily_cap",
            DAILY_CAP,
            "streak_bonus_per_day",
            "streak_max_bonus",
            "streak_grace_days",
            "streak_weekly_freezes",
            "streak_max_freezes",
            "streak_enabled",
        ],
    };
    /// The curve of the tiers, and what an absence costs.
    pub const LADDER: Part = Part {
        name: "ladder",
        columns: &[
            "ladder_tier_count",
            BASE_RP,
            "ladder_exponent",
            "ladder_divisions",
            "decay_grace_days",
            "decay_rp_per_day",
            "decay_percent_per_day",
            "decay_enabled",
            FLOOR,
        ],
    };
    /// What the bot says of a member who changes tier.
    pub const MESSAGES: Part = Part {
        name: "messages",
        columns: &["announce_promotion_message", "announce_demotion_message"],
    };
    /// Where it says it, and of whom.
    pub const PLACE: Part = Part {
        name: "place",
        columns: &[
            CHANNEL,
            "announce_promotions",
            "announce_demotions",
            "global_leaderboard",
        ],
    };
    /// Whether the tiers give their role.
    pub const TIER_ROLES: Part = Part {
        name: "tier_roles",
        columns: &["tier_roles_enabled", "tier_roles_exclusive"],
    };

    /// The form of `part`, with what `request` sent of it.
    pub fn sent(request: &Page, part: &Part) -> Self {
        let mut form = request.form::<Self>(part.name);
        // Brought back to its limit before its field refuses what its column can't hold.
        let cap = field_text(&form.form, DAILY_CAP).parse::<i64>();
        if cap.is_ok_and(|cap| cap > i64::from(HIGHEST_DAILY_CAP)) {
            form.add_value(DAILY_CAP, &HIGHEST_DAILY_CAP.to_string());
        }
        form
    }

    /// The settings of `part`, as `read` takes them. A number left empty isn't there: it
    /// stays as it was. A text left empty is `null`: none, or the usual one.
    pub fn settings(&self, part: &Part) -> Map<String, Value> {
        let settings = part.columns.iter().filter_map(|column| {
            let (name, sent) = (camel_case(column), field_text(&self.form, column));
            let value = if SWITCHES.iter().any(|(switch, _)| switch == column) {
                json!(sent == "true")
            } else if [FLOOR, CHANNEL].contains(column) || column.ends_with("_message") {
                json!(Some(sent).filter(|text| !text.is_empty()))
            } else {
                let number: f64 = sent.replace(',', ".").parse().ok()?;
                let is_percent = SHOWN_IN_PERCENT.contains(&name.as_str());
                json!(if is_percent { number / 100.0 } else { number })
            };
            Some((name, value))
        });
        settings.collect()
    }

    /// The settings sent, each brought back within its bounds; what can't be read
    /// is left as it was. The bounds matter: a share of points lost above 1 would
    /// empty an account in a day.
    pub fn read(sent: &Value) -> ActiveModel {
        let share = |name: &str, bounds: RangeInclusive<f64>| {
            number(sent.get(name)).map_or(NotSet, |number| {
                Set(number.clamp(*bounds.start(), *bounds.end()))
            })
        };
        let whole = |name: &str, bounds: RangeInclusive<f64>| {
            number(sent.get(name)).map_or(NotSet, |number| {
                Set(number.clamp(*bounds.start(), *bounds.end()).round() as i32)
            })
        };
        let switch = |name: &str| {
            let on = sent.get(name).and_then(Value::as_bool);
            on.map_or(NotSet, Set)
        };
        // Emptied, it goes back to none, or to the usual text.
        let text = |name: &str, longest: usize| {
            sent.get(name).map_or(NotSet, |text| {
                let text = cut_text(text.as_str().unwrap_or_default().trim(), longest);
                Set((!text.is_empty()).then(|| text.to_string()))
            })
        };
        ActiveModel {
            rp_per_xp: share("rpPerXp", 0.0..=10.0),
            reaction_rp: whole("reactionRp", 0.0..=100.0),
            reaction_daily_cap: whole("reactionDailyCap", 0.0..=500.0),
            daily_rp_cap: whole("dailyRpCap", 0.0..=f64::from(HIGHEST_DAILY_CAP)),
            streak_enabled: switch("streakEnabled"),
            streak_bonus_per_day: share("streakBonusPerDay", 0.0..=1.0),
            streak_max_bonus: share("streakMaxBonus", 0.0..=5.0),
            streak_grace_days: whole("streakGraceDays", 0.0..=7.0),
            streak_weekly_freezes: whole("streakWeeklyFreezes", 0.0..=7.0),
            streak_max_freezes: whole("streakMaxFreezes", 0.0..=14.0),
            decay_enabled: switch("decayEnabled"),
            decay_grace_days: whole("decayGraceDays", 0.0..=60.0),
            decay_rp_per_day: whole("decayRpPerDay", 0.0..=10_000.0),
            decay_percent_per_day: share("decayPercentPerDay", 0.0..=0.5),
            decay_floor_tier_key: text("decayFloorTierKey", usize::MAX),
            ladder_tier_count: whole("ladderTierCount", 2.0..=30.0),
            ladder_base_rp: whole("ladderBaseRp", 10.0..=5_000.0),
            ladder_exponent: share("ladderExponent", 1.0..=2.5),
            ladder_divisions: whole("ladderDivisions", 1.0..=5.0),
            tier_roles_enabled: switch("tierRolesEnabled"),
            tier_roles_exclusive: switch("tierRolesExclusive"),
            announce_channel_id: text("announceChannelId", usize::MAX),
            announce_promotions: switch("announcePromotions"),
            announce_demotions: switch("announceDemotions"),
            announce_promotion_message: text("announcePromotionMessage", LONGEST_MESSAGE),
            announce_demotion_message: text("announceDemotionMessage", LONGEST_MESSAGE),
            global_leaderboard: switch("globalLeaderboard"),
            ..Default::default()
        }
    }
}

impl RuniqueForm for RankingSettings {
    fn customize(form: &mut Forms) {
        for (name, least, most) in DECIMALS {
            decimal(form, name, least, most);
        }
        for (name, least, most) in WHOLE_NUMBERS {
            whole_number_field(form, name, least, most);
        }
        form.field_attr(BASE_RP, "aria-describedby", "id_ladder-ladderBaseRp-help");
        for (name, label) in SWITCHES {
            form.field(&BooleanField::new(name));
            form.field_attr(name, "aria-label", &t(&format!("dashboard.{label}")));
        }
        // The floor is a tier of the ladder sent with it, which isn't the one saved: no
        // list could be checked against. The list of channels keeps the one saved, even gone.
        for name in [FLOOR, CHANNEL] {
            form.field(&TextField::plaintext(name));
        }
        for (name, usual) in MESSAGES {
            form.field(
                &TextField::plaintext(name)
                    .rows(3)
                    .max_length(LONGEST_MESSAGE as u32, ""),
            );
            form.field_placeholder(name, &t(&format!("dashboard.{usual}")))
                .field_attr(name, "class", "level-code");
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
