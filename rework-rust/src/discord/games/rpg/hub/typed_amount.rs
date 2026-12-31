//! An amount typed in a form.
use base_writing::sent_values::leading_number;
use discord_shared::sending::calls::FormCall;
use guild_progression::refusals::Refusal;

/// The field it is typed in, in every form of `/rpg`.
pub const AMOUNT: &str = "montant";

pub trait TypedAmount {
    /// Refuses what isn't a number, nothing and less than nothing.
    fn amount(&self) -> Result<i64, Refusal>;
}

impl TypedAmount for FormCall {
    fn amount(&self) -> Result<i64, Refusal> {
        leading_number(self.text(AMOUNT).unwrap_or_default())
            .filter(|amount| *amount > 0)
            .ok_or_else(|| Refusal::of("rpg_hub_invalid_amount", &[]))
    }
}
