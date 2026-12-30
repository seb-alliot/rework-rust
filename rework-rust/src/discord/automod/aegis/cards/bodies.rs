//! What each card says.
// Bot: aegisAlerts.ts, `toxicCard`, `harassmentCard`, `longHarassmentCard`, `conflictCard`,
// `distressCard`.
use runique::{prelude::NaiveDateTime, translation::Lang};

use super::Body;
use crate::aegis::found::points;
use base_writing::sent_values::{cut_text, length};
use entities_protection::aegis_detection::Model;
use guild_moderation::bot_texts::said;

const RED: u32 = 0xed4245;
const YELLOW: u32 = 0xfee75c;
const BLUE: u32 = 0x5865f2;

const LONGEST_EXCERPT: usize = 900;
const LONGEST_AUTHORS: usize = 800;
const LONGEST_LIST: usize = 1000;

fn cut(text: &str, longest: usize) -> String {
    if length(text) <= longest {
        text.to_string()
    } else {
        format!("{}...", cut_text(text, longest - 3))
    }
}

fn fact(name: &str, value: &str) -> String {
    format!("**{name}** {value}")
}

fn block(name: &str, value: &str) -> String {
    format!("**{name}**\n{value}")
}

fn percent(score: f64) -> String {
    format!("{} %", points(score))
}

/// The sign that would close a block of code is shown as another.
fn without_code(text: &str) -> String {
    text.replace('`', "ˋ")
}

/// In a block of code: nothing in it becomes a mention or a link.
fn excerpt(detection: &Model, lang: Lang) -> String {
    let Some(excerpt) = detection.excerpt.as_deref().filter(|text| !text.is_empty()) else {
        return String::new();
    };
    let shown = cut(&without_code(excerpt), LONGEST_EXCERPT);
    let name = said(lang, "y3_aegis_excerpt", &[]);
    block(&name, &format!("```\n{shown}\n```"))
}

fn last_messages(excerpts: &[String], lang: Lang) -> String {
    if excerpts.is_empty() {
        return String::new();
    }
    let lines = excerpts
        .iter()
        .map(|text| format!("• {}", without_code(text)));
    let lines = lines.collect::<Vec<_>>().join("\n");
    let name = said(lang, "y3_aegis_last_messages", &[]);
    block(&name, &cut(&lines, LONGEST_LIST))
}

fn action(detection: &Model, lang: Lang) -> String {
    let key = match detection.action.as_str() {
        "DELETE" => "y3_aegis_act_delete",
        "WARN" => "y3_aegis_act_warn",
        "TIMEOUT" => "y3_aegis_act_timeout",
        "NICKNAME_RESET" => "y3_aegis_act_nick",
        "NICKNAME_WARN" => "y3_aegis_act_nick_warn",
        "NICKNAME_TIMEOUT" => "y3_aegis_act_nick_timeout",
        "SLOWMODE" => "y3_aegis_act_slowmode",
        "ALERT" => "y3_aegis_act_alert",
        "REVIEW" => "y3_aegis_act_review",
        "NONE" => "y3_aegis_act_none",
        other => return fact("Action", other),
    };
    fact("Action", &said(lang, key, &[]))
}

fn scores(detection: &Model, lang: Lang) -> Vec<String> {
    let toxicity = detection
        .toxicity
        .map_or_else(|| said(lang, "y3_aegis_unavailable", &[]), percent);
    let mut scores = vec![fact(&said(lang, "y3_aegis_toxicity", &[]), &toxicity)];
    if let Some(emotion) = detection.emotion.as_deref() {
        let felt = said(lang, &format!("y3_aegis_emo_{emotion}"), &[]);
        let felt = match detection.emotion_score {
            Some(score) => format!("{felt} ({})", percent(score)),
            None => felt,
        };
        scores.push(fact(&said(lang, "y3_aegis_emotion", &[]), &felt));
    }
    scores
}

pub fn toxic(detection: &Model, note: Option<&str>, lang: Lang) -> Body {
    let is_done = detection.status == "AUTO";
    let is_nickname = detection.source == "NICKNAME";
    let title = match (is_nickname, is_done) {
        (true, true) => "y3_aegis_t_nick_auto",
        (true, false) => "y3_aegis_t_nick_review",
        (false, true) => "y3_aegis_t_msg_auto",
        (false, false) => "y3_aegis_t_msg_review",
    };
    let late = detection.late.then(|| said(lang, "y3_aegis_late", &[]));
    let remarks: Vec<String> = late.into_iter().chain(note.map(str::to_string)).collect();

    let author_id = &detection.author_id;
    let member = format!("<@{author_id}> (`{author_id}`)");
    let mut facts = vec![fact(&said(lang, "y3_aegis_member", &[]), &member)];
    if let Some(target_id) = &detection.target_user_id {
        let target = format!("<@{target_id}>");
        facts.push(fact(&said(lang, "y3_aegis_target", &[]), &target));
    }
    if !is_nickname {
        let source = match detection.source.as_str() {
            "MESSAGE" => "Message".to_string(),
            "EDIT" => said(lang, "y3_aegis_src_edit", &[]),
            "TICKET" => "Ticket".to_string(),
            _ => "Source".to_string(),
        };
        facts.push(fact(&source, &format!("<#{}>", detection.channel_id)));
    }
    facts.push(action(detection, lang));
    facts.extend(scores(detection, lang));
    Body {
        color: if is_done { RED } else { YELLOW },
        title: said(lang, title, &[]),
        texts: vec![
            remarks.join("\n"),
            facts.join("\n"),
            excerpt(detection, lang),
        ],
    }
}

pub fn harassment(detection: &Model, count: usize, excerpts: &[String], lang: Lang) -> Body {
    let count = count.to_string();
    let values = [
        ("author", detection.author_id.as_str()),
        ("target", detection.target_user_id.as_deref().unwrap_or("")),
        ("count", &count),
    ];
    let channel = format!("<#{}>", detection.channel_id);
    let channel = fact(&said(lang, "y3_aegis_channel", &[]), &channel);
    Body {
        color: RED,
        title: said(lang, "y3_aegis_harass_title", &[]),
        texts: vec![
            said(lang, "y3_aegis_harass_desc", &values),
            format!("{channel}\n{}", action(detection, lang)),
            last_messages(excerpts, lang),
        ],
    }
}

/// The toxic messages a member got over days, from one author or several.
pub struct LongHarassment {
    pub count: usize,
    /// Who wrote how many, the most first.
    pub authors: Vec<(String, usize)>,
    pub since: NaiveDateTime,
    pub excerpts: Vec<String>,
    pub proofs: Vec<String>,
}

pub fn long_harassment(detection: &Model, found: &LongHarassment, lang: Lang) -> Body {
    let is_group = found.authors.len() > 1;
    let (title, told, named) = if is_group {
        (
            "y3_aegis_group_title",
            "y3_aegis_long_desc_group",
            "y3_aegis_authors",
        )
    } else {
        (
            "y3_aegis_repeat_title",
            "y3_aegis_long_desc",
            "y3_aegis_author",
        )
    };
    let (count, authors) = (found.count.to_string(), found.authors.len().to_string());
    let since = found.since.and_utc().timestamp().to_string();
    let values = [
        ("target", detection.target_user_id.as_deref().unwrap_or("")),
        ("count", &count),
        ("authors", &authors),
        ("ts", &since),
    ];
    let by_author = found.authors.iter();
    let by_author = by_author.map(|(id, count)| format!("<@{id}> ×{count}"));
    let by_author = by_author.collect::<Vec<_>>().join("\n");
    let proofs = found.proofs.iter().enumerate();
    let proofs = proofs.map(|(at, url)| format!("[{}]({url})", at + 1));
    let proofs = proofs.collect::<Vec<_>>().join(" · ");
    let proofs = if proofs.is_empty() {
        proofs
    } else {
        let name = said(lang, "y3_aegis_proofs", &[]);
        block(&name, &cut(&proofs, LONGEST_LIST))
    };
    Body {
        color: RED,
        title: said(lang, title, &[]),
        texts: vec![
            said(lang, told, &values),
            block(&said(lang, named, &[]), &cut(&by_author, LONGEST_AUTHORS)),
            action(detection, lang),
            last_messages(&found.excerpts, lang),
            proofs,
        ],
    }
}

/// `slowed` is the wait set and for how many minutes, `None` when it couldn't be.
pub fn conflict(
    detection: &Model,
    authors: &[String],
    count: usize,
    slowed: Option<(i32, i32)>,
    lang: Lang,
) -> Body {
    let count = count.to_string();
    let values = [
        ("count", count.as_str()),
        ("channel", &detection.channel_id),
    ];
    let told = said(lang, "y3_aegis_conflict_desc", &values);
    let slow_mode = match slowed {
        Some((seconds, minutes)) => {
            let (seconds, minutes) = (seconds.to_string(), minutes.to_string());
            let values = [("sec", seconds.as_str()), ("min", &minutes)];
            said(lang, "y3_aegis_slowmode_set", &values)
        }
        None => said(lang, "y3_aegis_slowmode_failed", &[]),
    };
    let authors = authors.iter().map(|id| format!("<@{id}>"));
    let authors = authors.collect::<Vec<_>>().join(" ");
    let involved = said(lang, "y3_aegis_involved", &[]);
    Body {
        color: YELLOW,
        title: said(lang, "y3_aegis_conflict_title", &[]),
        texts: vec![
            format!("{told}\n{slow_mode}"),
            block(&involved, &cut(&authors, LONGEST_LIST)),
        ],
    }
}

pub fn distress(detection: &Model, lang: Lang) -> Body {
    let felt = if detection.emotion.as_deref() == Some("fear") {
        "y3_aegis_fear_word"
    } else {
        "y3_aegis_sad_word"
    };
    let felt = said(lang, felt, &[]);
    let values = [
        ("author", detection.author_id.as_str()),
        ("channel", &detection.channel_id),
        ("emotion", &felt),
    ];
    let told = said(lang, "y3_aegis_distress_desc", &values);
    let hint = said(lang, "y3_aegis_distress_hint", &[]);
    Body {
        color: BLUE,
        title: said(lang, "y3_aegis_distress_title", &[]),
        texts: vec![format!("{told}\n{hint}"), excerpt(detection, lang)],
    }
}
