//! The panels of `/evaluations`.
use std::cmp::Reverse;

use runique::{prelude::*, translation::Lang};
use twilight_model::user::User;

use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_writing::format::grouped_number;
use discord_shared::{
    language::{said, said_with},
    screens::{
        account_picture::AccountPicture,
        lists::joined_within,
        panels::{DANGER, DARK, PRIMARY, Panel, SUCCESS, WARNING},
        progress_bar::progress_bar,
    },
};
use entities_team::staff_evaluation::Model as Evaluation;
use guild_staff::evaluation::evaluations::Overview;

fn word(lang: Lang, name: &str) -> String {
    said(lang, &format!("c2_evaluations_{name}"))
}

fn worded(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("c2_evaluations_{name}"), values)
}

fn day(date: NaiveDateTime, lang: Lang) -> String {
    let format = if lang == Lang::Fr {
        "%d/%m/%Y"
    } else {
        "%m/%d/%Y"
    };
    date.format(format).to_string()
}

fn color_of(score: i64) -> u32 {
    match score {
        75.. => SUCCESS,
        50.. => PRIMARY,
        30.. => WARNING,
        _ => DANGER,
    }
}

/// How the score moved since the evaluation before.
fn trend(lang: Lang, evaluation: &Evaluation) -> String {
    let change = evaluation.trend_delta;
    match evaluation.trend.as_str() {
        "UP" => format!(":success: +{change}"),
        "DOWN" => format!(":error: {change}"),
        _ => format!(":dot: {}", word(lang, "trend_stable")),
    }
}

/// Said instead of the evaluations, when there are none.
fn none(lang: Lang, emojis: &Emojis, title: &str, why: &str) -> Message {
    let panel = Panel {
        color: DARK,
        title: format!("{} {title}", emojis.draw(":stats:")),
        picture: None,
        parts: vec![Component::text(format!(
            "{} {}",
            emojis.draw(":info:"),
            word(lang, why)
        ))],
        footer: word(lang, "footer"),
    };
    panel.drawn(emojis)
}

/// The last evaluation of a member, then those before; the latest comes first.
pub fn member(lang: Lang, emojis: &Emojis, user: &User, evaluations: &[Evaluation]) -> Message {
    const BEFORE: usize = 3;

    let name = [("username", user.name.as_str())];
    let Some((latest, before)) = evaluations.split_first() else {
        let title = worded(lang, "list_title_user", &name);
        return none(lang, emojis, &title, "none_desc");
    };

    let mut texts = vec![scores(lang, emojis, latest), details(lang, latest)];
    if let Some(note) = latest.manager_note.as_ref().filter(|note| !note.is_empty()) {
        let label = word(lang, "label_manager_note");
        texts.push(format!("**:info: {label}**\n{note}"));
    }
    if !before.is_empty() {
        let lines = before.iter().take(BEFORE).map(|evaluation| {
            let (ended, score) = (day(evaluation.period_end, lang), evaluation.overall_score);
            format!(
                ":dot: {ended} · **{score}**/100 {}",
                trend(lang, evaluation)
            )
        });
        let lines: Vec<String> = lines.collect();
        let label = word(lang, "label_history");
        texts.push(format!("**:calendar: {label}**\n{}", lines.join("\n")));
    }
    let parts = texts.iter().flat_map(|text| {
        [
            Component::separator(true),
            Component::text(emojis.draw(text)),
        ]
    });
    let count = evaluations.len().to_string();
    let title = worded(lang, "profile_title", &name);
    let panel = Panel {
        color: color_of(latest.overall_score.into()),
        title: format!("{} {title}", emojis.draw(":stats:")),
        picture: Some(user.picture()),
        parts: parts.collect(),
        footer: worded(lang, "footer_count", &[("count", &count)]),
    };
    panel.drawn(emojis)
}

fn scores(lang: Lang, emojis: &Emojis, latest: &Evaluation) -> String {
    const LENGTH: usize = 8;

    let line = |name: &str, score: i32| {
        let bar = progress_bar(emojis, score.into(), LENGTH);
        format!(":dot: **{}** · {bar} `{score}/100`", word(lang, name))
    };
    [
        format!(
            "**{}** · **{}**/100 {}",
            word(lang, "label_score_global"),
            latest.overall_score,
            trend(lang, latest)
        ),
        String::new(),
        line("label_activity", latest.activity_score),
        line("label_moderation", latest.moderation_score),
        line("label_presence", latest.presence_score),
    ]
    .join("\n")
}

fn details(lang: Lang, latest: &Evaluation) -> String {
    let grouped = |number: i32| grouped_number(number.into(), lang.code());
    let (messages, voice) = (
        grouped(latest.total_messages),
        grouped(latest.total_voice_minutes),
    );
    let counts = [
        latest.sanctions_handled,
        latest.tickets_resolved,
        latest.meetings_attended,
        latest.meetings_total,
        latest.absence_days,
    ];
    let [sanctions, tickets, attended, total, absence] = counts.map(|count| count.to_string());
    let activity = [("messages", messages.as_str()), ("voice", &voice)];
    let handled = [("sanctions", sanctions.as_str()), ("tickets", &tickets)];
    let presence = [
        ("attended", attended.as_str()),
        ("total", &total),
        ("absence", &absence),
    ];
    [
        format!(
            "**:messages: {}** · {} → {}",
            word(lang, "label_details"),
            day(latest.period_start, lang),
            day(latest.period_end, lang)
        ),
        format!(":dot: {}", worded(lang, "msg_voice", &activity)),
        format!(":dot: {}", worded(lang, "sanctions_tickets", &handled)),
        format!(":dot: {}", worded(lang, "meetings_absences", &presence)),
    ]
    .join("\n")
}

/// The evaluation of the member `name` over the last `days`, just made.
pub fn made(lang: Lang, emojis: &Emojis, name: &str, days: i64, made: &Evaluation) -> Message {
    let days = days.to_string();
    let scores = [
        made.overall_score,
        made.activity_score,
        made.moderation_score,
        made.presence_score,
    ];
    let [score, activity, moderation, presence] = scores.map(|score| score.to_string());
    let summary = [
        ("activity", activity.as_str()),
        ("moderation", &moderation),
        ("presence", &presence),
    ];
    let lines = [
        format!(
            ":arrow: {}",
            worded(lang, "gen_member_line", &[("username", name)])
        ),
        format!(
            ":arrow: {}",
            worded(lang, "gen_period_line", &[("days", &days)])
        ),
        format!(
            ":arrow: {} {}",
            worded(lang, "gen_score_line", &[("score", &score)]),
            trend(lang, made)
        ),
        String::new(),
        format!(":dot: {}", worded(lang, "gen_scores_summary", &summary)),
    ];
    let panel = Panel {
        color: color_of(made.overall_score.into()),
        title: emojis.draw(&format!(":success: {}", word(lang, "generated_title"))),
        picture: None,
        parts: vec![
            Component::separator(true),
            Component::text(emojis.draw(&lines.join("\n"))),
        ],
        footer: word(lang, "footer"),
    };
    panel.drawn(emojis)
}

/// The last evaluation of each member of the staff, the best first.
pub fn overview(lang: Lang, emojis: &Emojis, overview: &Overview) -> Message {
    const LENGTH: usize = 6;
    /// Discord takes 4000 characters in a whole message.
    const LONGEST: usize = 3500;

    let mut latest = overview.latest();
    if latest.is_empty() {
        let title = word(lang, "overview_title_short");
        return none(lang, emojis, &title, "overview_none");
    }
    latest.sort_by_key(|evaluation| Reverse(evaluation.overall_score));
    let lines = latest.iter().enumerate().map(|(at, evaluation)| {
        let score = evaluation.overall_score;
        let bar = progress_bar(emojis, score.into(), LENGTH);
        let name = overview.name_of(&evaluation.staff_user_id);
        let trend = emojis.draw(&trend(lang, evaluation));
        format!("**{}.** {bar} `{score}` · {name} {trend}", at + 1)
    });
    let lines: Vec<String> = lines.collect();
    let more = |left: usize| said_with(lang, "y6_staff_more_many", &[("count", &left.to_string())]);
    let mean = overview.mean();
    let average = mean.to_string();
    let count = latest.len().to_string();
    let title = word(lang, "overview_title");
    let panel = Panel {
        color: color_of(mean),
        title: format!("{} {title}", emojis.draw(":stats:")),
        picture: None,
        parts: vec![
            Component::text(worded(lang, "avg_score_line", &[("avg", &average)])),
            Component::separator(true),
            Component::text(joined_within(&lines, "\n", LONGEST, more)),
        ],
        footer: worded(lang, "overview_footer", &[("count", &count)]),
    };
    panel.drawn(emojis)
}
