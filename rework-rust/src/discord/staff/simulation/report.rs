//! The report of a session, posted in the sandbox.
use runique::translation::Lang;

use base_discord::requests::messages::{Embed, Message};
use base_writing::{format::rounded, sent_values::cut_text};
use discord_shared::language::{said, said_with};

use super::scoring::Result;

const GOOD: u32 = 0x10_b981;
const AVERAGE: u32 = 0xf5_9e0b;
const BAD: u32 = 0xef_4444;

const MOST_ADVICE: usize = 5;
const LONGEST_FIELD: usize = 1024;

pub fn drawn(lang: Lang, trainee: &str, result: &Result) -> Message {
    let word = |name: &str| said(lang, &format!("x9_sim_report_{name}"));
    let Result {
        points,
        most_points,
        percent,
        correct,
        partial,
        missed,
        average_ms,
        advice,
    } = result;
    let seconds = rounded(f64::from(*average_ms) / 1000.0);
    let score = format!("**{percent} %** ({points}/{most_points})");
    let detail = format!("✅ {correct} · 🟠 {partial} · ❌ {missed}");
    let mut fields = vec![
        (word("score"), score, true),
        (word("avg_time"), format!("{seconds} s"), true),
        (word("detail"), detail, true),
    ];
    if !advice.is_empty() {
        let advice = advice.iter().take(MOST_ADVICE);
        let lines: Vec<String> = advice.map(|hint| format!("• {hint}")).collect();
        let lines = cut_text(&lines.join("\n"), LONGEST_FIELD).to_string();
        fields.push((word("advice"), lines, false));
    }
    Message::embed(Embed {
        title: word("title"),
        description: Some(said_with(lang, "x9_sim_report_desc", &[("name", trainee)])),
        color: match percent {
            80.. => GOOD,
            50.. => AVERAGE,
            _ => BAD,
        },
        fields,
        ..Embed::default()
    })
}
