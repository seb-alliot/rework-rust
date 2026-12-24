//! The busiest channels and members of the week on the home page: the rankings of
//! Analytics, without its filters.
use chrono_tz::Tz;

use super::rankings::{self, Dimension, Ranking};
use crate::{
    drawing::chart_card::{SERIES, written_number},
    overview::Ask,
    tools::filters::{Asked, Settings},
};
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        page::{member_visit::Visit, page_links::home_of},
        people::shown_members::MemberFiles,
    },
};

pub use super::rankings::TopList;

const DAYS: u32 = 7;

pub enum Ranked {
    Channels,
    Members,
}

/// Where the ranking is on the home page.
pub struct Place {
    /// What the address says already.
    pub kept: Vec<(&'static str, String)>,
    /// The ranking whose whole list is open.
    pub whole: Option<String>,
    /// The lines it shows.
    pub rows: usize,
}

pub async fn load(
    visit: &Visit,
    state: &Overview,
    zone: &Tz,
    place: Place,
    ranked: Ranked,
) -> TopList {
    let here = home_of(visit.guild_id());
    let mut settings = Settings::elsewhere(Asked::default(), &here, place.kept, DAYS);
    settings.all = place.whole;
    let ask = Ask {
        visit,
        settings: &settings,
        zone,
        api: String::new(),
        here: String::new(),
        may_delete_any: false,
    };
    let (id, title, icon, dimension) = match ranked {
        Ranked::Channels => (
            "top-channels-messages",
            "anx_top_channels_messages",
            "messages-square",
            Dimension::Channels,
        ),
        Ranked::Members => (
            "top-members-messages",
            "anx_top_members_messages",
            "users",
            Dimension::Members,
        ),
    };
    let ranking = Ranking {
        id,
        title,
        description: "home_last_7_days",
        icon,
        dimension,
        metric: "messages",
        color: SERIES[0],
        written: written_number,
        rows: place.rows,
    };
    rankings::load(&ask, "", &MemberFiles::of(visit, state), &ranking).await
}
