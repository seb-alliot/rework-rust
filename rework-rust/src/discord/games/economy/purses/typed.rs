//! What is typed after the commands of the economy.
use runique::prelude::DbErr;
use twilight_model::application::interaction::application_command::CommandOptionValue;

use discord_shared::sending::calls::CommandCall;
use guild_progression::refusals::{Refusal, Stopped};

pub const MEMBER: &str = "membre";
pub const AMOUNT: &str = "montant";
pub const STAKE: &str = "mise";
pub const ITEM: &str = "objet";
pub const QUANTITY: &str = "quantite";

pub trait Typed {
    /// The identifier of the member named, a bot refused with the text `to_bot`.
    fn named_member(&self, to_bot: &'static str) -> Result<String, Stopped>;

    /// The same while the command is being typed: Discord then sends nothing but the
    /// identifier.
    fn member_so_far(&self) -> Option<String>;

    /// A number, brought back to what a column holds.
    fn whole(&self, name: &str) -> Option<i32>;

    /// The item, and how many of it: one unless said otherwise.
    fn items(&self) -> Result<(&str, i32), Refusal>;
}

impl Typed for CommandCall {
    fn named_member(&self, to_bot: &'static str) -> Result<String, Stopped> {
        let Some(chosen) = self.member(MEMBER) else {
            return Err(DbErr::RecordNotFound("membre nommé".to_string()).into());
        };
        if chosen.user.bot {
            return Err(Refusal::of(to_bot, &[]).into());
        }
        Ok(chosen.user.id.to_string())
    }

    fn member_so_far(&self) -> Option<String> {
        let options = self.command.options.iter();
        let mut named = options.filter(|option| option.name == MEMBER);
        match named.next()?.value {
            CommandOptionValue::User(id) => Some(id.to_string()),
            _ => None,
        }
    }

    fn whole(&self, name: &str) -> Option<i32> {
        let number = self.integer(name)?;
        let nearest = if number < 0 { i32::MIN } else { i32::MAX };
        Some(i32::try_from(number).unwrap_or(nearest))
    }

    fn items(&self) -> Result<(&str, i32), Refusal> {
        let quantity = self.whole(QUANTITY).unwrap_or(1);
        if quantity <= 0 {
            return Err(Refusal::of("eco_err_quantity_positive", &[]));
        }
        Ok((self.text(ITEM).unwrap_or_default(), quantity))
    }
}
