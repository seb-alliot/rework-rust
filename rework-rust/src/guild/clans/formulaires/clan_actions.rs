//! What is done to the clans of `/dashboard/{guild_id}/clans` besides their
//! settings: points given by hand, a debt cleared, members moved between clans.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{field_text, ids_sent, several_ids};

/// Points given to a clan or to a member, or taken from them.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct HandGivenPoints {
    pub form: Forms,
}

/// Which debts are cleared with what is still staked.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct DebtClearing {
    pub form: Forms,
}

/// How members move towards the smaller clans, and the plan that was shown.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct Rebalancing {
    pub form: Forms,
}

impl HandGivenPoints {
    pub const NAME: &'static str = "hand_given_points";
    const MOST: f64 = 1_000_000.0;

    pub fn clan(&self) -> &str {
        field_text(&self.form, "clanId")
    }

    pub fn member(&self) -> &str {
        field_text(&self.form, "userId")
    }

    /// A whole number above zero; `None` for anything else.
    pub fn amount(&self) -> Option<i64> {
        let amount = field_text(&self.form, "amount")
            .parse::<f64>()
            .ok()?
            .round();
        (amount >= 1.0).then(|| amount.min(Self::MOST) as i64)
    }
}

impl DebtClearing {
    pub const NAME: &'static str = "clan_debt";

    pub fn takes_stakes_of(&self, user_id: &str) -> bool {
        ids_sent(&self.form, "engaged")
            .iter()
            .any(|id| id == user_id)
    }
}

impl Rebalancing {
    pub const NAME: &'static str = "clan_rebalancing";
    const LISTS: [&'static str; 3] = ["target", "excluded", "moves"];

    pub fn has_targets(&self) -> bool {
        !ids_sent(&self.form, "target").is_empty()
    }

    /// The members kept where they are: those already, with or without the one whose
    /// button was clicked.
    pub fn excluded(&self) -> Vec<String> {
        let back = field_text(&self.form, "included");
        let mut excluded = ids_sent(&self.form, "excluded");
        excluded.retain(|key| key != back);
        excluded
    }

    /// The draw shown before, for the same list to come out.
    pub fn seed(&self) -> Option<i64> {
        self.whole("seed")
    }

    /// What `/clans/rebalance/preview` reads at the bot.
    pub fn options(&self, seed: i64) -> Value {
        json!({
            "targetClanIds": ids_sent(&self.form, "target"),
            "targetSize": self.whole("size"),
            "protectAbove": self.whole("protect"),
            "excludedKeys": self.excluded(),
            "mode": field_text(&self.form, "mode"),
            "seed": seed,
        })
    }

    /// The moves of the plan shown, written `member:from:to`.
    pub fn moves(&self) -> Vec<Value> {
        ids_sent(&self.form, "moves")
            .iter()
            .filter_map(|shown| {
                let mut parts = shown.split(':');
                let (key, from, to) = (parts.next()?, parts.next()?, parts.next()?);
                Some(json!({ "key": key, "fromClanId": from, "toClanId": to }))
            })
            .collect()
    }

    /// A whole number, zero or more; nothing otherwise.
    fn whole(&self, name: &str) -> Option<i64> {
        let number = field_text(&self.form, name).parse::<i64>().ok()?;
        (number >= 0).then_some(number)
    }
}

impl FormAccess for HandGivenPoints {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["clanId", "userId", "amount"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl FormAccess for DebtClearing {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        several_ids(form, "engaged");
    }
}

impl FormAccess for Rebalancing {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["mode", "size", "protect", "seed", "included"] {
            form.field(&TextField::plaintext(name));
        }
        for name in Self::LISTS {
            several_ids(form, name);
        }
    }
}

impl RuniqueForm for HandGivenPoints {}
impl RuniqueForm for DebtClearing {}
impl RuniqueForm for Rebalancing {}
