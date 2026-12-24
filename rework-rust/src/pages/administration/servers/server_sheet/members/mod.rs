//! Who is on the server: how long they stay, where they come from, who writes
//! the most, who moderates, who is at risk, and whom it shares with the others.
mod bot_answers;
mod how_long_they_stay;
mod ranked_members;

use runique::prelude::*;

use crate::layout::figures::{Bars, Ranked, discord_image};
use bot_answers::Neighbour;
use how_long_they_stay::{Month, filled, retention_text};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};
use ranked_members::{active, age, badges, link, moderator, sheet_of, source, worn_tag};

pub use bot_answers::Answer;

const USUAL_LINES: usize = 10;

const MOST_LINKS: usize = 8;

const USUAL_EMPTY: &str = "cns_nothing_measured_list";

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
                profile.tags.into_iter().map(worn_tag).collect(),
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
                        &[
                            ("n", &number(gone.count)),
                            ("rate", &retention_text(gone.rate)),
                        ],
                    )
                }),
            neighbours: overlap
                .into_iter()
                .map(|other| Shared::of(other, guild_id))
                .collect(),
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
