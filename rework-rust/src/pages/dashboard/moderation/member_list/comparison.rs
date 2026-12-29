//! `/members/comparison?userIds=`: two members of the list side by side, a line for each
//! measure. The one who wins it stands out when the question makes sense (more messages,
//! fewer sanctions); what isn't known names nobody.
use runique::chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::PATH;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use guild_members::{directory::search, member_file::member_profile};
use tools::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::page_links::link_to,
    people::initial_avatars::own_avatar,
    writing::{
        kept_texts::kept_texts,
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, decimal, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/_member_comparison.html";

const TEXTS: &[&str] = &["mb_cmp_best", "mb_cmp_open_profile", "mb_cmp_partial"];

const UNKNOWN: &str = "---";

/// Which of the two values wins the line.
#[derive(Clone, Copy)]
enum Wins {
    Highest,
    Lowest,
    Nobody,
}

/// A line: its text, who wins it, and where its value is in what is `known` of a member.
type Measure = (&'static str, Wins, &'static str);

const SECTIONS: [(&str, &[Measure]); 4] = [
    (
        "mb_cmp_section_activity",
        &[
            // The oldest arrival wins: how long they have been there is what counts.
            ("mb_cmp_joined", Wins::Lowest, "/listed/guildJoinedAt"),
            ("mb_cmp_last_seen", Wins::Highest, "/listed/lastSeenAt"),
            ("mb_cmp_messages", Wins::Highest, "/listed/messageCount"),
            (
                "mb_cmp_messages_90d",
                Wins::Highest,
                "/insights/activity/totalMessages",
            ),
            (
                "mb_cmp_voice_90d",
                Wins::Highest,
                "/insights/activity/totalVoiceMinutes",
            ),
            (
                "mb_cmp_active_days_90d",
                Wins::Highest,
                "/insights/activity/activeDays",
            ),
        ],
    ),
    (
        "mb_cmp_section_progress",
        &[
            ("mb_cmp_level", Wins::Highest, "/summary/level/level"),
            (
                "mb_cmp_reputation",
                Wins::Highest,
                "/summary/reputation/received",
            ),
            ("mb_cmp_balance", Wins::Highest, "/summary/economy/balance"),
            (
                "mb_cmp_invites_kept",
                Wins::Highest,
                "/summary/invites/stillHere",
            ),
        ],
    ),
    (
        "mb_cmp_section_community",
        &[
            (
                "mb_cmp_suggestions",
                Wins::Highest,
                "/summary/community/suggestions",
            ),
            ("mb_cmp_tickets", Wins::Nobody, "/summary/support/tickets"),
            (
                "mb_cmp_giveaway_wins",
                Wins::Nobody,
                "/summary/community/giveawayWins",
            ),
        ],
    ),
    (
        "mb_cmp_section_moderation",
        &[
            ("mb_cmp_active_sanctions", Wins::Lowest, "/activeSanctions"),
            ("mb_cmp_warns", Wins::Lowest, "/insights/risk/warnCount"),
        ],
    ),
];

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Asked {
    /// The two members picked, as the script writes them: a list in JSON.
    user_ids: String,
}

/// As `components/member_sheet/comparison.html` takes it.
#[derive(Serialize)]
struct Comparison {
    caption: String,
    members: [Compared; 2],
    sections: Vec<Section>,
    /// The statistics of one of them can't be read.
    is_partial: bool,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Compared {
    name: String,
    avatar_url: Option<String>,
    href: String,
}

#[derive(Serialize)]
struct Section {
    title: String,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    label: String,
    values: [LocalDate; 2],
    /// 0 or 1, or -1 for nobody.
    best: i8,
}

pub(super) async fn compare(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let ids: Vec<String> = serde_json::from_str(&asked.user_ids).unwrap_or_default();
    let [first, second] = ids.as_slice() else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    if !ids.iter().all(|id| is_discord_id(id)) {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    }
    let (zone, first_known, second_known) = tokio::join!(
        visit.timezone(&engine),
        known(&visit, first),
        known(&visit, second),
    );
    let (zone, known) = (zone?, [first_known, second_known]);
    let members = [
        Compared::of(&visit, first, &known[0]),
        Compared::of(&visit, second, &known[1]),
    ];
    let sections = SECTIONS.iter().map(|(title, measures)| Section {
        title: text(title),
        rows: measures
            .iter()
            .map(|measure| Row::of(*measure, &known, &zone))
            .collect(),
    });
    let page = Comparison {
        caption: text_with(
            "mb_cmp_caption",
            &[("a", &members[0].name), ("b", &members[1].name)],
        ),
        sections: sections.collect(),
        is_partial: known.iter().any(|known| known["insights"].is_null()),
        members,
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "compare", &page).await)
}

/// What the list and the sheet tell of the member: `listed`, `summary`, `insights` and
/// `activeSanctions`, null for what can't be read.
fn known(visit: &Visit, id: &str) -> impl Future<Output = Value> {
    Box::pin(async move {
        let listed = read_answer::<Value>(async {
            let path = format!("/members/search?q={id}&limit=1&botFilter=all&serverStatus=all");
            search::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
        });
        let sheet = read_answer::<Value>(async {
            member_profile::read_summary(
                visit.engine(),
                visit.member.clone(),
                path_with("user_id", id)?,
                query_in("/summary?days=90")?,
            )
            .await
        });
        let (listed, sheet) = tokio::join!(listed, sheet);
        let mut known = sheet.unwrap_or_else(|| json!({}));
        known["listed"] = listed.map_or(Value::Null, |mut answer| answer["members"][0].take());
        // A signal of the sheet, missing for who has none.
        let sanctions = known["summary"]["signals"].as_array().map(|signals| {
            let active = signals
                .iter()
                .find(|signal| signal["key"] == "active_sanction");
            active.map_or_else(|| json!(0), |signal| signal["count"].clone())
        });
        known["activeSanctions"] = sanctions.unwrap_or_default();
        known
    })
}

impl Compared {
    fn of(visit: &Visit, id: &str, known: &Value) -> Self {
        let listed = &known["listed"];
        let named = [&listed["displayName"], &listed["username"]];
        let mut names = named.into_iter().filter_map(Value::as_str);
        Self {
            name: names
                .find(|name| !name.is_empty())
                .unwrap_or(id)
                .to_string(),
            avatar_url: own_avatar(listed["avatarUrl"].as_str()),
            href: link_to(visit.guild_id(), &format!("{PATH}/{id}")),
        }
    }
}

/// A value of a line, by what it is compared with and how it is written.
fn measured(value: Option<&Value>, zone: &Tz) -> Option<(f64, LocalDate)> {
    let value = value?;
    if let Some(date) = value.as_str() {
        let date = date.parse::<DateTime<Utc>>().ok()?;
        let written = LocalDate::of(&date, Written::Day, zone);
        return Some((date.timestamp_millis() as f64, written));
    }
    let count = value.as_f64()?;
    let written = match value.as_i64() {
        Some(whole) => number(whole),
        None => decimal(count, 1),
    };
    Some((count, LocalDate::said(written)))
}

impl Row {
    fn of((label, wins, at): Measure, known: &[Value; 2], zone: &Tz) -> Self {
        let [first, second] = known
            .each_ref()
            .map(|known| measured(known.pointer(at), zone));
        let best = match (&first, &second, wins) {
            (Some((first, _)), Some((second, _)), Wins::Highest) if first != second => {
                i8::from(first < second)
            }
            (Some((first, _)), Some((second, _)), Wins::Lowest) if first != second => {
                i8::from(first > second)
            }
            _ => -1,
        };
        let shown = [first, second].map(|value| {
            value.map_or_else(
                || LocalDate::said(UNKNOWN.to_string()),
                |(_, written)| written,
            )
        });
        Self {
            label: text(label),
            values: shown,
            best,
        }
    }
}
