//! A bar that fills up, drawn with the emojis of the bot (`buildProgressBar` of
//! `apps/bot/src/utils/emojis.ts`).
use base_discord::server_content::emojis::Emojis;

/// `percent` of a bar of `size` emojis, four at the least: it has two ends.
pub fn progress_bar(emojis: &Emojis, percent: f64, size: usize) -> String {
    let filled = (percent / 100.0 * size as f64).round() as usize;
    let bar: String = (0..size)
        .map(|at| {
            let part = match at {
                0 => "L",
                _ if at + 1 == size => "R",
                _ => "M",
            };
            let kind = if at < filled { "Full" } else { "Empty" };
            format!(":bar{kind}{part}:")
        })
        .collect();
    emojis.draw(&bar)
}
