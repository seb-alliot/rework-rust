//! What the pages of a site are made of: its icons, dates, counts and pictures,
//! as the bot draws them (`siteHtml.ts`, `blockContext.ts`).
use runique::chrono::{DateTime, Datelike, NaiveDateTime};
use runique::chrono_tz::{Europe::Paris, Tz};
use runique::translation::Lang;

use base_writing::{
    format::{grouped_number, iso_date},
    html::escaped,
};

/// The strokes of an icon, in a square of 24.
#[derive(Clone, Copy)]
pub struct Icon(&'static str);

pub const STAR: Icon = Icon(
    r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/>"#,
);
pub const LOCK: Icon = Icon(
    r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#,
);
pub const CHECK: Icon = Icon(r#"<path d="M20 6 9 17l-5-5"/>"#);
pub const MESSAGE: Icon = Icon(
    r#"<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"/>"#,
);
pub const FORUM: Icon = Icon(
    r#"<path d="M16 10a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 14.286V4a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/><path d="M20 9a2 2 0 0 1 2 2v10.286a.71.71 0 0 1-1.212.502l-2.202-2.202A2 2 0 0 0 17.172 19H10a2 2 0 0 1-2-2v-1"/>"#,
);
pub const FILE: Icon = Icon(
    r#"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#,
);

impl Icon {
    pub fn drawn(self, size: u8) -> String {
        format!(
            "<svg class=\"icon\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\" focusable=\"false\">{}</svg>",
            self.0
        )
    }
}

const FRENCH_MONTHS: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
const ENGLISH_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy)]
pub enum DateStyle {
    /// `28 déc. 2026`
    Medium,
    /// `28/12/2026`
    Short,
}

/// A date of the database, on the clock of Paris, readable by a machine too.
pub fn time_tag(date: &NaiveDateTime, lang: Lang, style: DateStyle) -> String {
    let day: DateTime<Tz> = date.and_utc().with_timezone(&Paris);
    let shown = match style {
        DateStyle::Short => day.format("%d/%m/%Y").to_string(),
        DateStyle::Medium => {
            let months = match lang.code() {
                "fr" => FRENCH_MONTHS,
                _ => ENGLISH_MONTHS,
            };
            let month = months[day.month0() as usize];
            format!("{} {month} {}", day.day(), day.year())
        }
    };
    format!("<time datetime=\"{}\">{shown}</time>", iso_date(date))
}

/// `count` in full, shortened from a hundred thousand on: `120 k`, `1,2 M`.
pub fn counted(count: i64, lang: Lang) -> String {
    const SHORTENED_FROM: i64 = 100_000;
    const MILLION: i64 = 1_000_000;
    if count < SHORTENED_FROM {
        return grouped_number(count, lang.code());
    }
    let is_french = lang.code() == "fr";
    let thousands = (count + 500) / 1000;
    if thousands < 1000 {
        return if is_french {
            format!("{thousands}\u{a0}k")
        } else {
            format!("{thousands}K")
        };
    }
    // One decimal below ten millions.
    let tenths = (count + MILLION / 20) / (MILLION / 10);
    let (whole, decimal) = (tenths / 10, tenths % 10);
    let shown = match (whole, decimal, is_french) {
        (10.., ..) => ((count + MILLION / 2) / MILLION).to_string(),
        (_, 0, _) => whole.to_string(),
        (.., true) => format!("{whole},{decimal}"),
        (.., false) => format!("{whole}.{decimal}"),
    };
    if is_french {
        format!("{shown}\u{a0}M")
    } else {
        format!("{shown}M")
    }
}

/// The picture of someone, the first letters of their name without one.
pub fn avatar(url: Option<&str>, name: &str) -> String {
    match url.filter(|url| !url.is_empty()) {
        Some(url) => format!(
            "<img class=\"avatar avatar-md\" src=\"{}\" alt=\"\" loading=\"lazy\" decoding=\"async\" referrerpolicy=\"no-referrer\">",
            escaped(url)
        ),
        None => {
            let letters: String = name
                .split_whitespace()
                .take(2)
                .filter_map(|word| word.chars().next())
                .flat_map(char::to_uppercase)
                .collect();
            let letters = if letters.is_empty() { "?" } else { &letters };
            format!(
                "<span class=\"avatar avatar-md avatar-fallback\" aria-hidden=\"true\">{}</span>",
                escaped(letters)
            )
        }
    }
}

pub fn empty(said: &str) -> String {
    format!("<p class=\"empty\">{}</p>", escaped(said))
}

/// A text of the bot in the language of the page, each `{name}` of `values`
/// replaced: it is put in the page as it is, escaped.
pub fn said(lang: Lang, key: &str, values: &[(&str, &str)]) -> String {
    let text = lang.get(&format!("bot.{key}")).into_owned();
    let text = values.iter().fold(text, |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    });
    escaped(&text)
}
