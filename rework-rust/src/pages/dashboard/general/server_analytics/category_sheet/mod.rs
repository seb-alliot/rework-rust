//! `/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}`: the sheet of a
//! category of channels, as `CategoryModal.svelte`. It has an address of its own in
//! place of a window over the page, and keeps the period of the page it is opened
//! from.
mod answer;
mod curves;
mod texts;

use chrono::NaiveDate;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use self::answer::{Answer, Channel, Member};
use super::{
    PATH,
    channels::quiet,
    chart_card::{ChartCard, SERIES, written_minutes, written_number},
    filters::{Asked, Settings},
    parts::{Bar, bars},
    sections::FREE_DAYS,
    sheet_parts::{CardFact, Picture},
};
use crate::{
    common::{format::is_discord_id, response::Failure},
    guild::{analytics::category_sheet, modules::plan::FREE},
    pages::dashboard::{
        layout::page_frame,
        shared::{
            charts::Chart,
            measures::PageTab,
            member_visit::Visit,
            page_links::{channel_sheet, link_to},
            route_answers::{path_with, query_in, read_long_answer_or_say},
            shown_members::{MemberFiles, ShownMember},
            translated_texts::{Texts, percent, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/dashboard/general/category_sheet.html";
const SUMMARY: &str = "resume";
const CHANNELS: &str = "salons";
const MEMBERS: &str = "membres";
const TABS: [(&str, &str); 3] = [
    (SUMMARY, "chd_tab_summary"),
    (CHANNELS, "anx_category_channels_title"),
    (MEMBERS, "anx_category_members_title"),
];
const PICTURES: usize = 4;
/// The channels and the members of the summary.
const FIRST: usize = 5;

#[derive(Deserialize)]
pub struct InPath {
    category_id: String,
    tab: Option<String>,
}

/// What `pages/dashboard/general/category_sheet.html` shows.
#[derive(Serialize)]
struct CategoryPage {
    name: String,
    /// `None` when the bot didn't answer.
    sheet: Option<Sheet>,
    /// Why there is no sheet.
    refusal: Option<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Sheet {
    pictures: Vec<Picture>,
    facts: Vec<CardFact>,
    tabs: Vec<PageTab>,
    /// Said when the period goes further back than the voice of the channels.
    voice_note: Option<String>,
    summary: Option<Summary>,
    channels: Option<Channels>,
    members: Option<Vec<ShownRow>>,
}

#[derive(Serialize)]
struct Summary {
    curve: Option<ChartCard>,
    /// Who writes, who speaks and who does both.
    split: Option<Chart>,
    members: Vec<ShownRow>,
    members_href: String,
    channels: Vec<Bar>,
    channel_count: String,
    channels_href: String,
}

#[derive(Serialize)]
struct Channels {
    written: Vec<Bar>,
    voice: Vec<Bar>,
    voice_color: &'static str,
}

/// A member, with their bar.
#[derive(Serialize)]
struct ShownRow {
    member: ShownMember,
    bar: Bar,
}

/// What each tab is made from.
struct Opened<'a> {
    guild_id: &'a str,
    files: &'a MemberFiles<'a>,
    answer: &'a Answer,
    today: NaiveDate,
    /// `/dashboard/{guild_id}/analytics/categories/{category_id}`
    here: &'a str,
}

pub async fn category_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (id, wanted) = match in_path {
        Ok(Path(InPath { category_id, tab })) if is_discord_id(&category_id) => (category_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let Query(asked) = asked.unwrap_or_default();
    let (shell, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let limit = (state.plan == FREE).then_some(FREE_DAYS);
    let settings = Settings::of(asked, visit.guild_id(), limit);
    let path = format!("/analytics/categories/{id}");
    let address = format!("{path}?{}", settings.period_query());
    let answer = read_long_answer_or_say::<Answer>(async {
        let category = path_with("category_id", &id)?;
        category_sheet::read(
            visit.engine(),
            visit.member.clone(),
            category,
            query_in(&address)?,
        )
        .await
    })
    .await;
    let here = link_to(visit.guild_id(), &path);
    let sheet = answer.as_ref().ok().map(|answer| {
        let files = MemberFiles::of(&visit, &state);
        let opened = Opened {
            guild_id: visit.guild_id(),
            files: &files,
            answer,
            today: Utc::now().with_timezone(&zone).date_naive(),
            here: &here,
        };
        opened.sheet(wanted.as_deref(), settings)
    });
    let page = CategoryPage {
        name: answer.as_ref().map_or_else(
            |_| text("anx_category_subtitle"),
            |answer| answer.name.clone(),
        ),
        sheet,
        refusal: answer.err(),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "page", &page).await)
}

impl Opened<'_> {
    fn sheet(&self, wanted: Option<&str>, settings: Settings) -> Sheet {
        let answer = self.answer;
        let tab = TABS
            .iter()
            .map(|(id, _)| *id)
            .find(|id| wanted == Some(*id))
            .unwrap_or(SUMMARY);
        let settings = settings.at(&format!("{}/{tab}", self.here));
        let at = |tab: &str| settings.over_period(&format!("{}/{tab}", self.here));
        let mut sheet = Sheet {
            pictures: answer
                .top_members
                .iter()
                .take(PICTURES)
                .map(|member| {
                    let name = member.name.as_deref().unwrap_or(&member.user_id);
                    let avatar_url = member.avatar_url.as_deref();
                    Picture::of(self.files, &member.user_id, name, avatar_url)
                })
                .collect(),
            facts: self.facts(at(CHANNELS)),
            tabs: TABS
                .iter()
                .map(|(id, name)| PageTab {
                    label: text(name),
                    icon: "",
                    href: at(id),
                    active: *id == tab,
                })
                .collect(),
            voice_note: (answer.range.days > answer.voice_history_days).then(|| {
                let days = answer.voice_history_days.to_string();
                text_with("anx_category_voice_history", &[("days", &days)])
            }),
            summary: None,
            channels: None,
            members: None,
        };
        match tab {
            CHANNELS => {
                sheet.channels = Some(Channels {
                    written: self.written(usize::MAX),
                    voice: self.voice(),
                    voice_color: SERIES[1],
                });
            }
            MEMBERS => sheet.members = Some(self.members(usize::MAX)),
            _ => {
                sheet.summary = Some(Summary {
                    curve: curves::curve(answer, &settings),
                    split: curves::members_split(answer, &settings),
                    members: self.members(FIRST),
                    members_href: at(MEMBERS),
                    channels: self.written(FIRST),
                    channel_count: written_number(answer.channels.len() as f64),
                    channels_href: at(CHANNELS),
                });
            }
        }
        sheet
    }

    fn facts(&self, channels_href: String) -> Vec<CardFact> {
        let figures = &self.answer.kpis;
        let mut facts = vec![
            CardFact::new(
                "anx_category_share",
                percent(figures.message_share.value, 1),
            ),
            CardFact::new("fiche_voice_share", percent(figures.voice_share, 1)),
            CardFact::new(
                "anx_category_channels_title",
                written_number(self.answer.channels.len() as f64),
            )
            .leading_to(channels_href),
        ];
        if let Some(first) = self
            .answer
            .channels
            .iter()
            .find(|channel| !channel.is_voice())
        {
            let fact = CardFact::new("fiche_top_channel", format!("#{}", first.name));
            facts.push(match channel_sheet(self.guild_id, &first.id) {
                Some(href) => fact.leading_to(href),
                None => fact,
            });
        }
        facts
    }

    /// The first `most` channels one writes in.
    fn written(&self, most: usize) -> Vec<Bar> {
        let channels = self.answer.channels.iter();
        self.channel_bars(
            channels
                .filter(|channel| !channel.is_voice())
                .take(most)
                .map(|channel| {
                    let bar = Bar {
                        label: format!("#{}", channel.name),
                        sub: quiet(channel.last_active_date.as_deref(), self.today),
                        value_label: written_number(channel.messages),
                        ..Bar::default()
                    };
                    (channel, bar, channel.messages)
                }),
        )
    }

    fn voice(&self) -> Vec<Bar> {
        let channels = self.answer.channels.iter();
        self.channel_bars(
            channels
                .filter(|channel| channel.is_voice())
                .map(|channel| {
                    let bar = Bar {
                        label: channel.name.clone(),
                        value_label: written_minutes(channel.voice_minutes),
                        ..Bar::default()
                    };
                    (channel, bar, channel.voice_minutes)
                }),
        )
    }

    fn channel_bars<'c>(&self, rows: impl Iterator<Item = (&'c Channel, Bar, f64)>) -> Vec<Bar> {
        let (items, values): (Vec<Bar>, Vec<f64>) = rows
            .map(|(channel, bar, value)| {
                let href = channel_sheet(self.guild_id, &channel.id);
                (Bar { href, ..bar }, value)
            })
            .unzip();
        bars(items, &values, None)
    }

    /// The first `most` members who make the category live.
    fn members(&self, most: usize) -> Vec<ShownRow> {
        let count = self.answer.top_members.len().min(most);
        let members = &self.answer.top_members[..count];
        let values: Vec<f64> = members.iter().map(|member| member.messages).collect();
        let items = members.iter().map(member_bar).collect();
        members
            .iter()
            .zip(bars(items, &values, None))
            .map(|(member, bar)| ShownRow {
                member: self.files.show(
                    &member.user_id,
                    member.name.as_deref(),
                    member.avatar_url.as_deref(),
                ),
                bar,
            })
            .collect()
    }
}

fn member_bar(member: &Member) -> Bar {
    Bar {
        value_label: text_with(
            "anx_category_member_messages",
            &[("count", &written_number(member.messages))],
        ),
        sub: (member.voice_minutes > 0.0).then(|| {
            text_with(
                "anx_category_member_voice",
                &[("time", &written_minutes(member.voice_minutes))],
            )
        }),
        ..Bar::default()
    }
}
