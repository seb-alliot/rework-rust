//! The blocks of the home page with what they show: only what those on screen need
//! is asked for.
mod answers;
mod shortcuts;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    cards::Card,
    layout::{Item, module_of},
};
use crate::home_blocks::{
    activity_card::ActivityCard,
    key_figures::{Analytics, Figure, figures, sanctions},
    server_life::{self, Around},
    server_team,
};
use answers::Answers;
use base_web::response::Failure;
use dashboard_frame::{layout::page_frame::Overview, visit::member_visit::Visit};
use page_management_center::overview::{Language, TimeZone};
use server_analytics_activity::home_rankings::TopList;
use shortcuts::{SHORTCUTS, Shortcut, running_modules};
use tools::{page::page_links::link_to, writing::translated_texts::text};

/// As `components/home/block.html` shows it: what is filled says what it is.
#[derive(Default, Serialize)]
pub struct Block {
    pub id: &'static str,
    cols: u8,
    rows: u8,
    title: String,
    figures: Option<Vec<Figure>>,
    activity: Option<ActivityCard>,
    language: Option<Language>,
    timezone: Option<TimeZone>,
    ranking: Option<TopList>,
    card: Option<Card>,
    shortcuts: Vec<Shortcut>,
    /// The key the browser keeps the notes under.
    notes: Option<String>,
    /// Said in place of what couldn't be read.
    missing: Option<String>,
    /// Holds its place until the script of the page asks for it.
    is_awaited: bool,
}

/// The blocks shown as the page opens. The others wait for the statistics, for the bot or
/// for other sites.
const AT_HAND: [&str; 8] = [
    "system",
    "notifications",
    "audit",
    "botLanguage",
    "timezone",
    "actions",
    "notes",
    "clockWeather",
];

/// What the blocks are made from.
pub struct Sources<'a> {
    pub engine: &'a AEngine,
    pub visit: &'a Visit,
    pub state: &'a Overview,
    pub zone: &'a Tz,
    pub asked: &'a Asked,
    /// The notifications left to read.
    pub unread: i64,
}

/// `items`: the blocks shown, in their order.
pub async fn load(from: &Sources<'_>, items: &[Item]) -> Result<Vec<Block>, Failure> {
    let mut answers = from.read(items).await?;
    Ok(items.iter().map(|item| answers.block(from, item)).collect())
}

/// The same as the page opens: those that take time to read only hold their place.
pub async fn load_first(from: &Sources<'_>, items: &[Item]) -> Result<Vec<Block>, Failure> {
    let is_at_hand = |item: &Item| AT_HAND.contains(&item.id);
    let at_hand: Vec<Item> = items
        .iter()
        .filter(|item| is_at_hand(item))
        .cloned()
        .collect();
    let mut answers = from.read(&at_hand).await?;
    let blocks = items.iter().map(|item| {
        if is_at_hand(item) {
            answers.block(from, item)
        } else {
            Block {
                is_awaited: true,
                ..Block::of(item)
            }
        }
    });
    Ok(blocks.collect())
}

impl Answers {
    fn block(&mut self, from: &Sources<'_>, item: &Item) -> Block {
        let (id, state, zone) = (from.visit.guild_id(), from.state, from.zone);
        let mut block = Block::of(item);
        match item.id {
            "liveStats" => {
                let members_page = state.may_view("members").then(|| link_to(id, "/members"));
                let shown = self
                    .analytics
                    .as_ref()
                    .map(|analytics| figures(analytics, members_page));
                block.figures = shown.filter(|figures| !figures.is_empty());
            }
            "analytics" => {
                block.activity = self.activity.as_ref().map(|activity| {
                    let period = from.asked.period().allowed_by(&state.plan);
                    ActivityCard::of(activity, period, from.asked.metric(), &state.plan, id)
                });
            }
            "system" => block.card = Some(running_modules(state, id)),
            "channels" => block.ranking = self.channels.take(),
            "members" => block.ranking = self.members.take(),
            "moderation" => block.card = Some(sanctions(self.analytics.as_ref(), item, id)),
            "notifications" => {
                block.card = Some(server_team::notifications(
                    &self.unread,
                    from.unread,
                    item,
                    id,
                ));
            }
            "staff" => {
                let (absences, meetings) = (self.absences.take(), self.meetings.take());
                block.card = Some(server_team::staff(absences, meetings, item, id, zone));
            }
            "audit" => block.card = Some(server_team::last_changes(&state.audit_trail, item, id)),
            "botLanguage" => block.language = self.saved.as_ref().map(Language::of),
            "timezone" => block.timezone = self.saved.as_ref().map(TimeZone::of),
            "actions" => {
                block.shortcuts = shortcuts(id);
            }
            "notes" => block.notes = Some(format!("staff_notes_{id}")),
            "news" => {
                block.title = text("home_kotbo_news");
                block.card = Some(server_life::news(self.changelog.as_ref(), item, zone));
            }
            "staffServer" => {
                block.card = Some(server_team::staff_server(self.staff_servers.as_deref(), id));
            }
            "clockWeather" => {}
            _ => block.card = self.section(from, item),
        }
        block.missing = block.says_nothing().then(|| text("home_no_data"));
        block
    }

    fn section(&self, from: &Sources<'_>, item: &Item) -> Option<Card> {
        let around = Around {
            guild_id: from.visit.guild_id(),
            guild_name: &from.state.guild_name,
            members: self.analytics.as_ref().and_then(Analytics::members),
            zone: from.zone,
        };
        self.sections.card(item, &around)
    }
}

fn shortcuts(guild_id: &str) -> Vec<Shortcut> {
    SHORTCUTS
        .into_iter()
        .map(|(name, icon, tone, path)| Shortcut {
            label: text(name),
            icon,
            tone,
            href: link_to(guild_id, path),
        })
        .collect()
}

impl Block {
    fn of(item: &Item) -> Self {
        Self {
            id: item.id,
            cols: item.col_span,
            rows: item.row_span,
            title: module_of(item.id)
                .map(|module| text(&module.text_name("title")))
                .unwrap_or_default(),
            ..Self::default()
        }
    }

    fn says_nothing(&self) -> bool {
        self.id != "clockWeather"
            && self.figures.is_none()
            && self.activity.is_none()
            && self.language.is_none()
            && self.timezone.is_none()
            && self.ranking.is_none()
            && self.card.is_none()
            && self.shortcuts.is_empty()
            && self.notes.is_none()
    }
}
