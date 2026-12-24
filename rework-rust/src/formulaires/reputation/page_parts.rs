//! The forms of `/dashboard/{guild_id}/reputation`. The first two give the settings
//! `guild::reputation::settings::change` reads, which holds their limits; the others
//! go to the bot, which gives and takes the roles that go with the points.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::{
    role_tier_lines::{add_tier_lines, tiers_sent},
    settings_parts::{id_sent, ids_sent, numbers_sent, several_ids, toggle, toggles_sent, written},
};

/// Who thanks whom, how often and what it gives.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ThanksRules {
    pub form: Forms,
}

/// The roles the points bring, and where they are announced.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TierEditor {
    pub form: Forms,
}

/// Points given to a member, or taken from them.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PointsAdjustment {
    pub form: Forms,
}

/// The member who loses all their points.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MemberReset {
    pub form: Forms,
}

impl ThanksRules {
    pub const NAME: &'static str = "thanks_rules";
    const NUMBERS: [&'static str; 6] = [
        "dailyLimit",
        "minAccountAgeDays",
        "minMemberDays",
        "sameMemberCooldownDays",
        "xpPerRep",
        "coinsPerRep",
    ];
    const LISTS: [&'static str; 3] = ["excludedRoleIds", "excludedChannelIds", "reactionEmojis"];
    const BY_REACTION: &'static str = "reactionEnabled";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = numbers_sent(&self.form, &Self::NUMBERS);
        settings.extend(toggles_sent(&self.form, &[Self::BY_REACTION]));
        for name in Self::LISTS {
            settings.insert(name.to_string(), json!(ids_sent(&self.form, name)));
        }
        settings
    }
}

impl TierEditor {
    pub const NAME: &'static str = "reputation_tiers";
    const CHANNEL: &'static str = "announceChannelId";

    pub fn settings(&self) -> Map<String, Value> {
        let mut settings = Map::new();
        let channel = id_sent(&self.form, Self::CHANNEL);
        settings.insert(Self::CHANNEL.to_string(), channel);
        if let Some(tiers) = tiers_sent(&self.form) {
            settings.insert("tiers".to_string(), tiers);
        }
        settings
    }
}

impl PointsAdjustment {
    pub const NAME: &'static str = "points_adjustment";
    const REMOVES: &'static str = "remove";

    /// What the bot reads for the member `user_id`: the points are under 0 to take
    /// some.
    pub fn body_for(&self, user_id: &str) -> Value {
        let points = written(&self.form, "amount").parse::<i64>().unwrap_or(0);
        let takes = written(&self.form, "direction") == Self::REMOVES;
        let reason = Some(written(&self.form, "reason")).filter(|reason| !reason.is_empty());
        json!({
            "userId": user_id,
            "amount": if takes { points.saturating_neg() } else { points },
            "reason": reason,
        })
    }

    pub fn member(&self) -> &str {
        written(&self.form, "userId")
    }
}

impl MemberReset {
    pub const NAME: &'static str = "member_reset";

    pub fn member(&self) -> &str {
        written(&self.form, "userId")
    }
}

impl FormAccess for ThanksRules {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in Self::NUMBERS {
            form.field(&NumericField::float(name));
        }
        toggle(form, Self::BY_REACTION);
        for name in Self::LISTS {
            several_ids(form, name);
        }
    }
}

impl FormAccess for TierEditor {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        add_tier_lines(form);
        form.field(&TextField::plaintext(Self::CHANNEL));
    }
}

impl FormAccess for PointsAdjustment {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("userId"));
        form.field(&NumericField::integer("amount"));
        form.field_required("amount", true);
        form.field(&TextField::plaintext("reason"));
        form.field(&TextField::plaintext("direction"));
    }
}

impl FormAccess for MemberReset {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext("userId"));
    }
}

impl RuniqueForm for ThanksRules {}
impl RuniqueForm for TierEditor {}
impl RuniqueForm for PointsAdjustment {}
impl RuniqueForm for MemberReset {}
