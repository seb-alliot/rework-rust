//! What the tabs of the sheet show.
use runique::prelude::*;

use crate::{
    channel_sheet::days::{DayRow, Week},
    drawing::sheet_parts::{Fact, Person},
    member_views::member_curve::ChartCard,
};
use pages_core::dashboard::shared::people::identity_card::Badge;
use pages_core::dashboard::shared::people::identity_card::CardFact;
use pages_core::dashboard::shared::people::identity_card::Picture;

/// As `components/data/identity_card.html` takes it.
#[derive(Serialize)]
pub(super) struct Rail {
    pub(super) subtitle: String,
    pub(super) icon: &'static str,
    pub(super) pictures: Vec<Picture>,
    pub(super) badges: Vec<Badge>,
    pub(super) facts: Vec<CardFact>,
}

#[derive(Serialize)]
pub(super) struct Summary {
    pub(super) description: String,
    pub(super) peak: Option<String>,
    pub(super) curve: Option<ChartCard>,
    pub(super) share: String,
    pub(super) rank: String,
    pub(super) active_days: i64,
    pub(super) period: String,
    pub(super) a_day: String,
    pub(super) authors: String,
    pub(super) voice: String,
    pub(super) voice_share: String,
    pub(super) people: People,
    pub(super) people_href: String,
    pub(super) health_description: String,
    pub(super) health: Vec<Fact>,
    pub(super) is_excluded: bool,
}

#[derive(Serialize)]
pub(super) struct ActivityTab {
    pub(super) curve: Option<ChartCard>,
    pub(super) week: Week,
    pub(super) days: Vec<DayRow>,
}

#[derive(Serialize)]
pub(super) struct People {
    /// For who may open a member.
    pub(super) may_open: bool,
    pub(super) total: String,
    pub(super) rows: Vec<Row>,
    /// Said when there is nobody.
    pub(super) empty: String,
}

#[derive(Serialize)]
pub(super) struct Row {
    pub(super) rank: usize,
    pub(super) person: Person,
    pub(super) value: String,
    pub(super) percent: f64,
}
