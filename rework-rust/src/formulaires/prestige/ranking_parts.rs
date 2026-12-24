//! The settings of the ranking, one form for each part of the page that is saved
//! alone: `/dashboard/{guild_id}/prestige`. Each gives its `settings` under the
//! names `guild::prestige::change_settings` reads, which keeps them within bounds.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use crate::formulaires::shared::settings_parts::{decimal, whole, written};

/// Discord refuses longer messages.
const LONGEST_MESSAGE: u32 = 1800;
const LONGEST_REASON: u32 = 200;

/// The settings the forms show in percent: 0.05 is 5.
pub const SHOWN_IN_PERCENT: [&str; 3] =
    ["streakBonusPerDay", "streakMaxBonus", "decayPercentPerDay"];
/// The sets of settings ready to use.
const PRESET_IDS: [&str; 5] = ["classic", "sprint", "esport", "compact", "marathon"];

/// What earns points, and what a streak of active days adds.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PointGains {
    pub form: Forms,
}

/// The curve of the tiers, and what an absence costs.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TierLadder {
    pub form: Forms,
}

/// What the bot says of a member who changes tier.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TierMessages {
    pub form: Forms,
}

/// Where it says it, and of whom.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AnnouncementPlace {
    pub form: Forms,
}

/// Whether the tiers give their role.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TierRoleSwitches {
    pub form: Forms,
}

/// The role of one tier: the address names the tier.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TierRoleLink {
    pub form: Forms,
}

/// One of `PRESET_IDS`.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RankingPreset {
    pub form: Forms,
}

/// Points given to a member, or taken from them.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MemberPoints {
    pub form: Forms,
}

impl PointGains {
    pub const NAME: &'static str = "gains";
    const NUMBERS: [&'static str; 9] = [
        "rpPerXp",
        "reactionRp",
        "reactionDailyCap",
        "dailyRpCap",
        "streakBonusPerDay",
        "streakMaxBonus",
        "streakGraceDays",
        "streakWeeklyFreezes",
        "streakMaxFreezes",
    ];

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = numbers_in(&self.form, &Self::NUMBERS);
        settings.extend(switches_in(&self.form, &["streakEnabled"]));
        settings
    }
}

impl TierLadder {
    pub const NAME: &'static str = "ladder";
    const NUMBERS: [&'static str; 7] = [
        "ladderTierCount",
        "ladderBaseRp",
        "ladderExponent",
        "ladderDivisions",
        "decayGraceDays",
        "decayRpPerDay",
        "decayPercentPerDay",
    ];

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = numbers_in(&self.form, &Self::NUMBERS);
        settings.extend(switches_in(&self.form, &["decayEnabled"]));
        settings.extend(texts_in(&self.form, &["decayFloorTierKey"]));
        settings
    }
}

impl TierMessages {
    pub const NAME: &'static str = "messages";
    const MESSAGES: [&'static str; 2] = ["announcePromotionMessage", "announceDemotionMessage"];

    pub fn settings(&self) -> Map<String, Value> {
        texts_in(&self.form, &Self::MESSAGES).into_iter().collect()
    }
}

impl AnnouncementPlace {
    pub const NAME: &'static str = "place";
    const CHANNEL: &'static str = "announceChannelId";
    const SWITCHES: [(&'static str, &'static str); 3] = [
        ("announcePromotions", "prg_field_announce_promotions"),
        ("announceDemotions", "prg_field_announce_demotions"),
        ("globalLeaderboard", "prg_field_global"),
    ];

    pub fn settings(&self) -> Map<String, Value> {
        texts_in(&self.form, &[Self::CHANNEL])
            .into_iter()
            .chain(switches_in(
                &self.form,
                &Self::SWITCHES.map(|(name, _)| name),
            ))
            .collect()
    }
}

impl TierRoleSwitches {
    pub const NAME: &'static str = "tier_roles";
    const SWITCHES: [&'static str; 2] = ["tierRolesEnabled", "tierRolesExclusive"];

    pub fn settings(&self) -> Map<String, Value> {
        switches_in(&self.form, &Self::SWITCHES)
            .into_iter()
            .collect()
    }
}

impl TierRoleLink {
    pub const NAME: &'static str = "tier_role";

    /// `None` takes the role off the tier.
    pub fn role(&self) -> Option<&str> {
        Some(written(&self.form, "roleId")).filter(|id| !id.is_empty())
    }
}

impl RankingPreset {
    pub const NAME: &'static str = "preset";

    pub fn picked(&self) -> &str {
        written(&self.form, "preset")
    }
}

impl MemberPoints {
    pub const NAME: &'static str = "points";
    const TAKES: &'static str = "take";

    /// The points to add, under 0 to take some.
    pub fn delta(&self) -> i64 {
        let amount = written(&self.form, "amount").parse().unwrap_or(0);
        if written(&self.form, "way") == Self::TAKES {
            -amount
        } else {
            amount
        }
    }

    pub fn reason(&self) -> &str {
        written(&self.form, "reason")
    }
}

/// The numbers written, a percentage as a share. One left empty isn't there: it
/// stays as it was.
fn numbers_in(form: &Forms, names: &[&str]) -> Map<String, Value> {
    names
        .iter()
        .filter_map(|name| {
            let number: f64 = written(form, name).replace(',', ".").parse().ok()?;
            let is_percent = SHOWN_IN_PERCENT.contains(name);
            let number = if is_percent { number / 100.0 } else { number };
            Some((ToString::to_string(&name), json!(number)))
        })
        .collect()
}

fn switches_in(form: &Forms, names: &[&str]) -> Vec<(String, Value)> {
    names
        .iter()
        .map(|name| (ToString::to_string(&name), json!(written(form, name) == "true")))
        .collect()
}

/// `null` for one left empty: none, or the usual text.
fn texts_in(form: &Forms, names: &[&str]) -> Vec<(String, Value)> {
    names
        .iter()
        .map(|name| {
            let text = Some(written(form, name)).filter(|text| !text.is_empty());
            (ToString::to_string(&name), json!(text))
        })
        .collect()
}

/// `label`: the text that names it for a screen reader.
fn switch(form: &mut Forms, name: &str, label: &str) {
    form.field(&BooleanField::new(name));
    form.field_attr(name, "aria-label", &t(&format!("dashboard.{label}")));
}

impl FormAccess for PointGains {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        decimal(form, "rpPerXp", 0.0, 10.0);
        whole(form, "reactionRp", 0, Some(100));
        whole(form, "reactionDailyCap", 0, Some(500));
        whole(form, "dailyRpCap", 0, None);
        switch(form, "streakEnabled", "prg_field_streak_enabled");
        whole(form, "streakBonusPerDay", 0, Some(100));
        whole(form, "streakMaxBonus", 0, Some(500));
        whole(form, "streakGraceDays", 0, Some(7));
        whole(form, "streakWeeklyFreezes", 0, Some(7));
        whole(form, "streakMaxFreezes", 0, Some(14));
    }
}

impl FormAccess for TierLadder {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        whole(form, "ladderTierCount", 2, Some(30));
        whole(form, "ladderBaseRp", 10, Some(5_000));
        form.field_attr(
            "ladderBaseRp",
            "aria-describedby",
            "id_ladder-ladderBaseRp-help",
        );
        decimal(form, "ladderExponent", 1.0, 2.5);
        whole(form, "ladderDivisions", 1, Some(5));
        switch(form, "decayEnabled", "prg_field_decay_enabled");
        whole(form, "decayGraceDays", 0, Some(60));
        whole(form, "decayRpPerDay", 0, Some(10_000));
        whole(form, "decayPercentPerDay", 0, Some(50));
        // A tier of the ladder sent with it, which isn't the one saved: no list
        // could be checked against.
        form.field(&TextField::plaintext("decayFloorTierKey"));
    }
}

impl FormAccess for TierMessages {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for (name, usual) in Self::MESSAGES.into_iter().zip([
            "prg_message_default_promotion",
            "prg_message_default_demotion",
        ]) {
            form.field(
                &TextField::plaintext(name)
                    .rows(3)
                    .max_length(LONGEST_MESSAGE, ""),
            );
            form.field_placeholder(name, &t(&format!("dashboard.{usual}")))
                .field_attr(name, "class", "level-code");
        }
    }
}

impl FormAccess for AnnouncementPlace {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page: its list keeps the channel saved, even gone.
        form.field(&TextField::plaintext(Self::CHANNEL));
        for (name, label) in Self::SWITCHES {
            switch(form, name, label);
        }
    }
}

impl FormAccess for TierRoleSwitches {
    impl_form_access!();

    // Drawn by the page: they are inside the form of the ladder, and belong to
    // another one.
    fn register_fields(form: &mut Forms) {
        for name in Self::SWITCHES {
            form.field(&BooleanField::new(name));
        }
    }
}

impl FormAccess for TierRoleLink {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("roleId"));
    }
}

impl FormAccess for RankingPreset {
    impl_form_access!();

    // Drawn by the page, as cards.
    fn register_fields(form: &mut Forms) {
        let mut field = RadioField::new("preset");
        for id in PRESET_IDS {
            field = field.add_choice(id, "");
        }
        form.field(&field);
        form.field_required("preset", true);
    }
}

impl FormAccess for MemberPoints {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&NumericField::integer("amount").min_i64(1, ""));
        form.field_required("amount", true)
            .field_placeholder("amount", "100");
        form.field(&TextField::plaintext("reason").max_length(LONGEST_REASON, ""));
        // The two buttons.
        let ways = RadioField::new("way")
            .add_choice("give", "")
            .add_choice(Self::TAKES, "");
        form.field(&ways);
        form.field_required("way", true);
    }
}

impl RuniqueForm for PointGains {}
impl RuniqueForm for TierLadder {}
impl RuniqueForm for TierMessages {}
impl RuniqueForm for AnnouncementPlace {}
impl RuniqueForm for TierRoleSwitches {}
impl RuniqueForm for TierRoleLink {}
impl RuniqueForm for RankingPreset {}
impl RuniqueForm for MemberPoints {}
