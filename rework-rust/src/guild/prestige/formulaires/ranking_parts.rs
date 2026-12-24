//! What the page of the ranking sends beside its settings: the role of a tier, a set of
//! settings picked, the points of a member. The last goes to the bot.
use runique::prelude::*;

use form_shared::settings_parts::field_text;

const LONGEST_REASON: u32 = 200;

/// The sets of settings ready to use.
const PRESET_IDS: [&str; 5] = ["classic", "sprint", "esport", "compact", "marathon"];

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

impl TierRoleLink {
    pub const NAME: &'static str = "tier_role";

    /// `None` takes the role off the tier.
    pub fn role(&self) -> Option<&str> {
        Some(field_text(&self.form, "roleId")).filter(|id| !id.is_empty())
    }
}

impl RankingPreset {
    pub const NAME: &'static str = "preset";

    pub fn picked(&self) -> &str {
        field_text(&self.form, "preset")
    }
}

impl MemberPoints {
    pub const NAME: &'static str = "points";
    const TAKES: &'static str = "take";

    /// The points to add, under 0 to take some.
    pub fn delta(&self) -> i64 {
        let amount = field_text(&self.form, "amount").parse().unwrap_or(0);
        if field_text(&self.form, "way") == Self::TAKES {
            -amount
        } else {
            amount
        }
    }

    pub fn reason(&self) -> &str {
        field_text(&self.form, "reason")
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

impl RuniqueForm for TierRoleLink {}
impl RuniqueForm for RankingPreset {}
impl RuniqueForm for MemberPoints {}
