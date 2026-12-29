//! How long, in the words of the bot.
// Bot: sanctionService.ts, `formatDurationFr`; dcDetectionService.ts, `formatAgeLabel`.
use runique::chrono::TimeDelta;
use runique::translation::Lang;

use guild_moderation::bot_texts::said;

/// The days, hours and minutes of `age`; its seconds when it has none of them.
pub(super) fn said_age(lang: Lang, age: TimeDelta) -> String {
    let seconds = age.num_seconds().max(1);
    let named = |(count, unit): (i64, &str)| {
        let number = if count > 1 { "many" } else { "one" };
        let key = format!("y5_sanctionService_{unit}_{number}");
        said(lang, &key, &[("count", &count.to_string())])
    };
    let parts: Vec<String> = [
        (seconds / 86_400, "day"),
        (seconds % 86_400 / 3600, "hour"),
        (seconds % 3600 / 60, "minute"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(named)
    .collect();
    if parts.is_empty() {
        named((seconds, "second"))
    } else {
        parts.join(" ")
    }
}
