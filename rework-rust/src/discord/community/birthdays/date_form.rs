//! The button of the permanent message, and the form where a member writes their date.
use super::answers::{celebrating_server, months, save_date};
use base_discord::requests::messages::menus::Choice;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::forms::{Form, MenuField, TextField},
    sending::calls::{ComponentCall, FormCall},
};
use guild_birthdays::dates;

pub const PANEL: &str = "bday:panel";
pub const FORM: &str = "bday:modal";

const DAY: &str = "day";
const MONTH: &str = "month";
const CALENDAR: &str = "calendar";
const YES: &str = "yes";
const NO: &str = "no";

/// Opens the form, filled in with the date already given.
pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = celebrating_server(call).await? else {
        return Ok(());
    };
    let lang = call.lang;
    let saved = dates::of_member(&call.engine.db, guild_id, &call.user_id).await?;

    let mut day = TextField::line(DAY)
        .hint(said(lang, "bday_modal_day_placeholder"))
        .at_least(1)
        .at_most(2);
    if let Some(saved) = &saved {
        day = day.holding(saved.day.to_string());
    }
    let saved_month = saved.as_ref().map(|saved| saved.month);
    let month_choices = (1..).zip(months(lang)).map(|(number, name)| Choice {
        label: (*name).to_string(),
        value: number.to_string(),
        is_chosen: saved_month == Some(number),
        ..Choice::default()
    });
    // No unless they said yes: an agreement is given, never supposed.
    let is_shown = saved.is_some_and(|saved| saved.show_in_calendar);
    let calendar_choice = |name: &str, value: &str, is_chosen: bool| Choice {
        label: said(lang, name),
        value: value.to_string(),
        is_chosen,
        ..Choice::default()
    };
    let calendar_choices = vec![
        calendar_choice("bday_modal_calendar_no", NO, !is_shown),
        calendar_choice("bday_modal_calendar_yes", YES, is_shown),
    ];

    let form = Form::new(FORM, said(lang, "bday_modal_title"))
        .with(said(lang, "bday_modal_day_label"), day)
        .with(
            said(lang, "bday_modal_month_label"),
            MenuField::<3>::of_choices(MONTH, month_choices.collect()),
        )
        .with(
            said(lang, "bday_modal_calendar_label"),
            MenuField::<3>::of_choices(CALENDAR, calendar_choices),
        );
    call.open_form(&form).await
}

pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = celebrating_server(call).await? else {
        return Ok(());
    };
    // Digits alone: "+3" isn't a day. Zero is no day either, and is refused as such.
    let day = call.text(DAY).unwrap_or_default().trim();
    let is_day = day.bytes().all(|digit| digit.is_ascii_digit());
    let day: i32 = day.parse().ok().filter(|_| is_day).unwrap_or(0);
    let month = chosen(call, MONTH).and_then(|month| month.parse().ok());
    let agreed = chosen(call, CALENDAR).as_deref() == Some(YES);
    save_date(call, guild_id, (day, month.unwrap_or(0)), Some(agreed)).await
}

fn chosen(call: &FormCall, name: &str) -> Option<String> {
    call.chosen(name)?.into_iter().next()
}
