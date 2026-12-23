//! Who is on the server: how long they stay, where they come from, who writes
//! the most, who moderates, who is at risk, and whom it shares with the others.
use chrono::NaiveDate;
use runique::prelude::*;

use crate::{
    common::format::is_discord_id,
    pages::{
        administration::figures::{Bars, NOTHING, Ranked, discord_image, voice},
        dashboard::{
            shared::translated_texts::{number, percent, text, text_with},
            staff::planning::clock::month_and_year,
        },
    },
};

const USUAL_LINES: usize = 10;
const MOST_LINKS: usize = 8;
const USUAL_EMPTY: &str = "cns_nothing_measured_list";
/// Out of 100, what a server keeps of those who join.
const WELL_KEPT: f64 = 70.0;
const BARELY_KEPT: f64 = 40.0;

/// What the bot answers: `/api/admin/insights/guilds/{id}/members`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    cohorts: Vec<Cohort>,
    profile: Profile,
    top_members: Vec<Active>,
    staff: Staff,
    at_risk: AtRisk,
    sources: Option<Sources>,
    newcomers: Option<Newcomers>,
    overlap: Vec<Neighbour>,
}

/// Those who joined in a month, and the percentage still there later.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cohort {
    /// `2026-12`.
    month: String,
    joined: i64,
    still_here: Option<f64>,
    d1: Option<f64>,
    d7: Option<f64>,
    d30: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Profile {
    humans: i64,
    bots: i64,
    account_age: Ages,
    locales: Vec<Locale>,
    tags: Vec<Tag>,
    roles: Vec<Role>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Ages {
    buckets: Vec<Age>,
}

#[derive(Deserialize)]
struct Age {
    key: String,
    count: f64,
}

#[derive(Deserialize)]
struct Locale {
    locale: String,
    count: f64,
}

/// The tag of another server, worn here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tag {
    guild_id: String,
    name: Option<String>,
    icon_url: Option<String>,
    tag: Option<String>,
    count: f64,
}

#[derive(Deserialize)]
struct Role {
    name: String,
    count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Active {
    name: String,
    avatar_url: Option<String>,
    messages: f64,
    voice_minutes: f64,
    staff: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Staff {
    declared: i64,
    acting: i64,
    idle_declared: i64,
    moderators: Vec<Moderator>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moderator {
    name: String,
    avatar_url: Option<String>,
    sanctions: f64,
    declared: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct AtRisk {
    sanctions: Vec<Sanctioned>,
    toxic: Vec<Toxic>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sanctioned {
    name: String,
    avatar_url: Option<String>,
    count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Toxic {
    name: String,
    avatar_url: Option<String>,
    toxic: f64,
    analyzed: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Sources {
    tracked: i64,
    kinds: Vec<Source>,
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct Source {
    kind: String,
    joined: f64,
    retention: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    code: String,
    label: Option<String>,
    joined: f64,
    retention: Option<f64>,
    is_vanity: bool,
}

#[derive(Deserialize)]
struct Newcomers {
    left24h: Gone,
}

#[derive(Deserialize)]
struct Gone {
    count: i64,
    rate: Option<f64>,
}

/// Another server with some of the same members.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Neighbour {
    guild_id: String,
    name: Option<String>,
    icon_url: Option<String>,
    shared: i64,
}

#[derive(Serialize)]
pub struct Members {
    months: Vec<Month>,
    profile_about: String,
    ages: Bars,
    /// None when no language is known.
    locales: Option<Bars>,
    roles: Bars,
    tags: Bars,
    active_about: String,
    active: Bars,
    staff_badges: Vec<Badge>,
    moderators: Bars,
    risk_about: String,
    sanctioned: Bars,
    toxic: Option<Bars>,
    sources_about: String,
    sources: Option<Bars>,
    links: Option<Bars>,
    /// How many left within a day.
    left_soon: Option<String>,
    neighbours: Vec<Shared>,
}

#[derive(Serialize)]
struct Month {
    name: String,
    joined: String,
    kept: [Kept; 4],
}

#[derive(Serialize)]
struct Kept {
    value: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Shared {
    name: String,
    icon: Option<String>,
    href: Option<String>,
    count: String,
    /// Where the script reads who they are.
    reads: String,
}

impl Members {
    /// `days`: over how many the answer goes.
    pub fn of(answer: Answer, guild_id: &str, days: &str) -> Self {
        let Answer {
            cohorts,
            profile,
            top_members,
            staff,
            at_risk,
            sources,
            newcomers,
            overlap,
        } = answer;
        let over = [("days", days)];
        let sources = sources.unwrap_or_default();
        Self {
            months: cohorts.iter().map(Month::of).collect(),
            profile_about: text_with(
                "cns_profile_about",
                &[
                    ("humans", &number(profile.humans)),
                    ("bots", &number(profile.bots)),
                ],
            ),
            ages: Bars::of(
                profile.account_age.buckets.iter().map(age).collect(),
                USUAL_EMPTY,
            ),
            locales: filled(
                profile.locales.into_iter(),
                |spoken| Ranked::new(spoken.locale, spoken.count),
                USUAL_LINES,
            ),
            roles: Bars::of(
                profile
                    .roles
                    .into_iter()
                    .map(|role| Ranked::new(role.name, role.count))
                    .collect(),
                "cns_roles_empty",
            ),
            tags: Bars::of(
                profile.tags.into_iter().map(worn).collect(),
                "cns_tags_empty",
            ),
            active_about: text_with("cns_active_about", &over),
            active: Bars::of(
                top_members.into_iter().map(active).collect(),
                "cns_active_empty",
            ),
            staff_badges: badges(&staff),
            moderators: Bars::of(
                staff.moderators.into_iter().map(moderator).collect(),
                "cns_moderators_empty",
            ),
            risk_about: text_with("cns_risk_about", &over),
            sanctioned: Bars::of(
                at_risk
                    .sanctions
                    .into_iter()
                    .map(|member| {
                        Ranked::new(member.name, member.count)
                            .sub(text("cns_risk_sanctions"))
                            .image(member.avatar_url.as_deref())
                    })
                    .collect(),
                "cns_risk_empty",
            ),
            toxic: filled(
                at_risk.toxic.into_iter(),
                |member| {
                    let analyzed = number(member.analyzed);
                    Ranked::new(member.name, member.toxic)
                        .sub(text_with("cns_risk_analyzed", &[("n", &analyzed)]))
                        .image(member.avatar_url.as_deref())
                },
                USUAL_LINES,
            ),
            sources_about: text_with(
                "cns_sources_about",
                &[("n", &number(sources.tracked)), ("days", days)],
            ),
            sources: (sources.tracked > 0).then(|| {
                let came = sources.kinds.iter().filter(|kind| kind.joined > 0.0);
                Bars::of(came.map(source).collect(), USUAL_EMPTY)
            }),
            links: filled(
                // Without any arrival, the card says only that.
                sources.links.into_iter().filter(|_| sources.tracked > 0),
                link,
                MOST_LINKS,
            ),
            left_soon: newcomers
                .map(|newcomers| newcomers.left24h)
                .filter(|gone| gone.count > 0)
                .map(|gone| {
                    text_with(
                        "cns_left_soon",
                        &[("n", &number(gone.count)), ("rate", &kept(gone.rate))],
                    )
                }),
            neighbours: overlap
                .into_iter()
                .map(|other| Shared::of(other, guild_id))
                .collect(),
        }
    }
}

/// A ranking whose heading shows only with something under it.
fn filled<T>(
    items: impl Iterator<Item = T>,
    ranked: impl Fn(T) -> Ranked,
    first: usize,
) -> Option<Bars> {
    let items: Vec<Ranked> = items.map(ranked).collect();
    (!items.is_empty())
        .then(|| Bars::written(items, USUAL_EMPTY, first, |value| number(value as i64)))
}

/// `82,5 %`, or a dash.
fn kept(value: Option<f64>) -> String {
    value.map_or_else(|| NOTHING.to_string(), |value| percent(value, 1))
}

fn retention(value: Option<f64>) -> String {
    text_with("cns_retention", &[("rate", &kept(value))])
}

fn age(age: &Age) -> Ranked {
    let label = match age.key.as_str() {
        "under1d" => text("cns_age_under_1d"),
        "under7d" => text("cns_age_under_7d"),
        "under30d" => text("cns_age_under_30d"),
        "under365d" => text("cns_age_under_365d"),
        "over365d" => text("cns_age_over_365d"),
        other => other.to_string(),
    };
    Ranked::new(label, age.count)
}

fn sheet_of(guild_id: &str) -> Option<String> {
    is_discord_id(guild_id).then(|| format!("{}/{guild_id}", super::PARENT))
}

fn worn(tag: Tag) -> Ranked {
    let href = sheet_of(&tag.guild_id);
    let ranked = Ranked::new(tag.name.unwrap_or(tag.guild_id), tag.count)
        .sub(tag.tag.unwrap_or_default())
        .image(tag.icon_url.as_deref());
    match href {
        Some(href) => ranked.leading_to(href),
        None => ranked,
    }
}

fn active(member: Active) -> Ranked {
    let mut about = text_with("cns_in_voice", &[("time", &voice(member.voice_minutes))]);
    if member.staff {
        about = format!("{about} · {}", text("cns_staff"));
    }
    Ranked::new(member.name, member.messages)
        .sub(about)
        .image(member.avatar_url.as_deref())
}

fn badges(staff: &Staff) -> Vec<Badge> {
    let badge = |name: &str, count: i64, tone: &'static str| Badge {
        label: text_with(name, &[("n", &number(count))]),
        tone,
    };
    let mut badges = vec![
        badge("cns_staff_declared", staff.declared, "neutral"),
        badge("cns_staff_acting", staff.acting, "primary"),
    ];
    if staff.idle_declared > 0 {
        badges.push(badge("cns_staff_idle", staff.idle_declared, "warning"));
    }
    badges
}

fn moderator(member: Moderator) -> Ranked {
    let about = if member.declared {
        "cns_moderator_declared"
    } else {
        "cns_moderator_undeclared"
    };
    Ranked::new(member.name, member.sanctions)
        .sub(text(about))
        .image(member.avatar_url.as_deref())
}

fn source(source: &Source) -> Ranked {
    let label = match source.kind.as_str() {
        "invite" => text("cns_source_invite"),
        "vanity" => text("cns_source_vanity"),
        "label" => text("cns_source_label"),
        "unknown" => text("cns_source_unknown"),
        other => other.to_string(),
    };
    Ranked::new(label, source.joined).sub(retention(source.retention))
}

fn link(link: Link) -> Ranked {
    let mut about = retention(link.retention);
    if link.is_vanity {
        about = format!("{about} · {}", text("cns_link_vanity"));
    }
    Ranked::new(link.label.unwrap_or(link.code), link.joined).sub(about)
}

impl Month {
    fn of(cohort: &Cohort) -> Self {
        let first = format!("{}-01", cohort.month).parse::<NaiveDate>();
        Self {
            name: first.map_or_else(|_| cohort.month.clone(), month_and_year),
            joined: number(cohort.joined),
            kept: [cohort.d1, cohort.d7, cohort.d30, cohort.still_here].map(Kept::of),
        }
    }
}

impl Kept {
    fn of(value: Option<f64>) -> Self {
        Self {
            value: kept(value),
            tone: match value {
                None => "neutral",
                Some(value) if value >= WELL_KEPT => "success",
                Some(value) if value >= BARELY_KEPT => "warning",
                Some(_) => "danger",
            },
        }
    }
}

impl Shared {
    fn of(other: Neighbour, guild_id: &str) -> Self {
        Self {
            icon: discord_image(other.icon_url.as_deref()),
            href: sheet_of(&other.guild_id),
            count: number(other.shared),
            reads: format!(
                "/api/admin/insights/guilds/{guild_id}/overlap/{}",
                other.guild_id
            ),
            name: other.name.unwrap_or(other.guild_id),
        }
    }
}
