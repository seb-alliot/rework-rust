//! What the page shows of what is asked.
use runique::prelude::*;

use super::{PERIODS, Picked, VIEWS, page_texts::TEXTS};
use crate::server_sheet::{
    activity::Activity,
    answer::Sheet,
    members::{Answer, Members},
    overview::Overview,
    setup::{Entry, Moderation, Setup},
};
use administration_frame::figures::discord_image;
use tools::{
    figures::measures::PageTab,
    page::{
        filter_links::CountedFilter,
        page_links::{home_of, query_of},
    },
    people::initial_avatars::initial_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

/// What `pages/administration/server_sheet.html` shows.
#[derive(Serialize)]
pub(super) struct ServerSheet {
    pub(super) id: String,
    pub(super) icon: Option<String>,
    initial: String,
    /// `None` once the bot left: nothing more is done there.
    pub(super) links: Option<Links>,
    views: Vec<CountedFilter>,
    periods: Vec<PageTab>,
    /// Why there is no sheet.
    failure: Option<String>,
    sheet: Option<Shown>,
    text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Links {
    dashboard: String,
    wrapped: String,
}

#[derive(Serialize)]
struct Shown {
    /// The part of the sheet that is open.
    view: &'static str,
    banner: Option<String>,
    overview: Overview,
    activity: Activity,
    setup: Setup,
    moderation: Moderation,
    journal: Vec<Entry>,
    /// `None` until they are asked for, or when they can't be read.
    members: Option<Members>,
    members_failure: Option<String>,
}

/// The name of the server and what is said under it.
pub(super) fn headed(sheet: &Sheet) -> (String, String) {
    let mut about = vec![text_with(
        "cns_members_count",
        &[("n", &number(sheet.totals.member_count))],
    )];
    if !sheet.present {
        about.push(text("cns_sheet_gone"));
    }
    if let Some(rank) = sheet.fleet.rank {
        about.push(text_with(
            "cns_sheet_rank",
            &[("rank", &number(rank)), ("of", &number(sheet.fleet.of))],
        ));
    }
    let name = sheet.guild.name.clone();
    (
        name.unwrap_or_else(|| text("cns_server_unknown")),
        about.join(" · "),
    )
}

impl ServerSheet {
    pub(super) fn of(
        id: String,
        sheet: Result<Sheet, String>,
        members: Option<Result<Answer, String>>,
        picked: Picked,
    ) -> Self {
        let (sheet, failure) = match sheet {
            Ok(sheet) => (Some(sheet), None),
            Err(why) => (None, Some(why)),
        };
        let guild = sheet.as_ref().map(|sheet| &sheet.guild);
        let count_of = |view: &str| {
            let sheet = sheet.as_ref()?;
            let count = match view {
                "setup" => sheet.modules.iter().filter(|module| module.enabled).count(),
                "journal" => sheet.audit.len(),
                _ => return None,
            };
            Some(number(count as i64))
        };
        Self {
            icon: guild.and_then(|guild| discord_image(guild.icon.as_deref())),
            initial: guild
                .and_then(|guild| guild.name.as_deref())
                .map(initial_of)
                .unwrap_or_default(),
            links: sheet.as_ref().filter(|sheet| sheet.present).map(|_| Links {
                dashboard: home_of(&id),
                wrapped: format!("/admin/wrapped{}", query_of(&[("guild", &id)])),
            }),
            views: VIEWS
                .iter()
                .map(|(view, label)| CountedFilter {
                    label: text(label),
                    href: Picked { view, ..picked }.link(),
                    active: *view == picked.view,
                    count: count_of(view),
                })
                .collect(),
            periods: PERIODS
                .iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: Picked { days, ..picked }.link(),
                    active: *days == picked.days,
                })
                .collect(),
            failure,
            sheet: sheet.map(|sheet| Shown::of(&sheet, members, &id, &picked)),
            text: kept_texts(TEXTS),
            id,
        }
    }
}

impl Shown {
    pub(super) fn of(
        sheet: &Sheet,
        members: Option<Result<Answer, String>>,
        id: &str,
        picked: &Picked,
    ) -> Self {
        let (members, members_failure) = match members {
            Some(Ok(answer)) => (Some(Members::of(answer, id, picked.days)), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        Self {
            view: picked.view,
            banner: discord_image(sheet.guild.banner.as_deref()),
            overview: Overview::of(sheet, picked),
            activity: Activity::of(sheet),
            setup: Setup::of(sheet),
            moderation: Moderation::of(sheet),
            journal: sheet.audit.iter().map(Entry::of).collect(),
            members,
            members_failure,
        }
    }
}
