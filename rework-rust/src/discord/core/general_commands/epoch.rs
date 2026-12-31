//! `/epoch`: a Unix timestamp written as a date, or a date as a timestamp
//! (`apps/bot/src/commands/utility/epoch.ts`).
use runique::chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, SubsecRound};

use base_database::db::now;
use base_discord::requests::messages::{Embed, Message};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};

const LATEST: i64 = 9_999_999_999;

/// Why what was typed can't be read: the start of its two texts.
type Unreadable = &'static str;

pub async fn convert(call: &CommandCall) -> Result<(), Failed> {
    let typed = call.text("value").filter(|typed| !typed.is_empty());
    let (date, result) = match typed.map(read).transpose() {
        Ok(Some(date)) => (date, "b1_epoch_result_converted"),
        Ok(None) => (now().trunc_subsecs(0), "b1_epoch_result_current"),
        Err(why) => {
            let [title, details] =
                ["title", "desc"].map(|part| said(call.lang, &format!("{why}_{part}")));
            let embed = embeds::failure(call.lang, &title, details).await;
            return call.answer_privately(&Message::embed(embed)).await;
        }
    };
    let timestamp = date.and_utc().timestamp().to_string();
    let shown = format!("<t:{timestamp}:F>");
    let values = [("ts", timestamp.as_str()), ("date", shown.as_str())];
    let details = said_with(call.lang, result, &values);
    let title = said(call.lang, "b1_epoch_conversion_title");
    let iso = format!("`{}`", iso_date(&date));
    let for_discord = said(call.lang, "b1_epoch_field_discord");
    let embed = Embed {
        fields: vec![
            ("ISO 8601".to_string(), iso, false),
            (for_discord, shown, false),
        ],
        ..embeds::info(call.lang, &title, details).await
    };
    call.answer(&Message::embed(embed)).await
}

/// A timestamp, or a date as 2024-04-04, which starts at midnight.
fn read(typed: &str) -> Result<NaiveDateTime, Unreadable> {
    if typed.bytes().all(|byte| byte.is_ascii_digit()) {
        let timestamp = typed.parse().ok().filter(|timestamp| *timestamp <= LATEST);
        let date = timestamp.and_then(|timestamp| DateTime::from_timestamp(timestamp, 0));
        return date
            .map(|date| date.naive_utc())
            .ok_or("b1_epoch_invalid_ts");
    }
    if !is_written_as_date(typed) {
        return Err("b1_epoch_unrecognized");
    }
    // Bot: 2024-02-30 was taken for the first of March.
    let date = NaiveDate::parse_from_str(typed, "%Y-%m-%d");
    let date = date.map_err(|_| "b1_epoch_invalid_date")?;
    Ok(date.and_time(NaiveTime::MIN))
}

fn is_written_as_date(typed: &str) -> bool {
    typed.len() == 10
        && typed.bytes().enumerate().all(|(place, byte)| match place {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        })
}
