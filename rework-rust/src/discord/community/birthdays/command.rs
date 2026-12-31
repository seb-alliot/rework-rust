//! `/birthday`: the member writes, erases or reads their own date.
use super::answers::{date_in_words, said_of_calendar, save_date, tell};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use guild_birthdays::dates;

pub async fn birthday(call: &CommandCall) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let Some(guild_id) = call.guild_id.as_deref() else {
        return tell(call, said(lang, "b5_guild_only")).await;
    };
    match call.path().as_slice() {
        ["set"] => {
            // What isn't a number of a date is no date either.
            let number = |name| {
                let typed = call.integer(name);
                typed.and_then(|typed| i32::try_from(typed).ok())
            };
            let date = (
                number("day").unwrap_or_default(),
                number("month").unwrap_or_default(),
            );
            save_date(call, guild_id, date, call.boolean("visible")).await
        }
        ["remove"] => {
            let is_removed = dates::remove(db, guild_id, &call.user_id).await?;
            let name = if is_removed {
                "bday_removed"
            } else {
                "bday_none"
            };
            tell(call, said(lang, name)).await
        }
        ["show"] => {
            let Some(saved) = dates::of_member(db, guild_id, &call.user_id).await? else {
                return tell(call, said(lang, "bday_none")).await;
            };
            let date = date_in_words(saved.day, saved.month, lang);
            let shown = said_with(lang, "bday_show_current", &[("date", &date)]);
            let calendar = said_of_calendar(saved.show_in_calendar, lang);
            tell(call, format!("{shown}\n{calendar}")).await
        }
        _ => Ok(()),
    }
}
