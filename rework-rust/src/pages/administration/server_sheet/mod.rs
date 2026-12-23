//! `/admin/servers/{guild_id}`: all the bot knows of a server. Its parts come
//! together and `shown_panels.js` goes from one to the other, but for the
//! members, longer to read, which are asked for when they are opened.
pub(super) mod activity;
pub(super) mod answer;
mod members;
pub(super) mod overview;
mod setup;

use runique::prelude::*;

use self::{
    activity::Activity,
    answer::Sheet,
    members::{Answer, Members},
    overview::{CURVES, DRAWINGS, Overview},
    setup::{Entry, Moderation, Setup},
};
use super::{console::Console, figures::discord_image, visit::Visit};
use crate::{
    common::format::is_discord_id,
    pages::dashboard::shared::{
        initial_avatars::initial_of,
        measures::PageTab,
        page_links::{home_of, query_of},
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/administration/server_sheet.html";
const PARENT: &str = "/admin/servers";
const MEMBERS: &str = "members";
/// The parts of the sheet and their names.
const VIEWS: [(&str, &str); 6] = [
    ("overview", "cns_sheet_overview"),
    ("activity", "cns_sheet_activity"),
    (MEMBERS, "cns_members"),
    ("setup", "cns_sheet_setup"),
    ("moderation", "cns_space_moderation"),
    ("journal", "cns_sheet_journal"),
];
const PERIODS: [(&str, &str); 3] = [
    ("7", "cns_days_7"),
    ("30", "cns_days_30"),
    ("90", "cns_days_90"),
];
const USUAL_PERIOD: &str = "30";

const TEXTS: &[&str] = &[
    "asrv_invite_error",
    "asrv_no_invite",
    "cns_access_title",
    "cns_active_title",
    "cns_admin_missing",
    "cns_ages_title",
    "cns_arrivals",
    "cns_billing_link",
    "cns_categories_about",
    "cns_categories_title",
    "cns_channels_about",
    "cns_channels_title",
    "cns_cohorts_about",
    "cns_cohorts_empty",
    "cns_cohorts_title",
    "cns_content_empty",
    "cns_content_habits",
    "cns_content_title",
    "cns_content_types",
    "cns_copy_id",
    "cns_curve_hint",
    "cns_drawing_label",
    "cns_ending",
    "cns_flow_title",
    "cns_health_out_of",
    "cns_heat_about",
    "cns_heat_title",
    "cns_heat_unit",
    "cns_identity_title",
    "cns_invite",
    "cns_journal_about",
    "cns_journal_empty",
    "cns_journal_link",
    "cns_journal_title",
    "cns_kept_1d",
    "cns_kept_30d",
    "cns_kept_7d",
    "cns_languages_title",
    "cns_links_title",
    "cns_metrics_label",
    "cns_module_none",
    "cns_modules_title",
    "cns_month",
    "cns_never_recorded",
    "cns_nothing_measured",
    "cns_off",
    "cns_on",
    "cns_open_dashboard",
    "cns_period",
    "cns_profile_title",
    "cns_retry",
    "cns_risk_title",
    "cns_roles_title",
    "cns_sanctions_title",
    "cns_shared_about",
    "cns_shared_empty",
    "cns_shared_first",
    "cns_shared_title",
    "cns_shared_who",
    "cns_shared_with",
    "cns_sheet_health",
    "cns_sheet_label",
    "cns_sources_empty",
    "cns_sources_title",
    "cns_staff_about",
    "cns_staff_title",
    "cns_still_here",
    "cns_tags_title",
    "cns_toxic_title",
    "cns_sheet_wrapped",
    "pf_copied",
];

#[derive(Deserialize)]
pub struct GuildInPath {
    guild_id: String,
}

/// What of the sheet is shown.
#[derive(Deserialize)]
pub struct Asked {
    days: Option<String>,
    view: Option<String>,
    curve: Option<String>,
    drawing: Option<String>,
}

/// The same once checked. Its links say it whole: the script reads there what
/// each one shows.
#[derive(Clone, Copy)]
struct Picked {
    days: &'static str,
    view: &'static str,
    curve: &'static str,
    drawing: &'static str,
}

/// What `pages/administration/server_sheet.html` shows.
#[derive(Serialize)]
struct ServerSheet {
    id: String,
    icon: Option<String>,
    initial: String,
    /// `None` once the bot left: nothing more is done there.
    links: Option<Links>,
    views: Vec<View>,
    periods: Vec<PageTab>,
    /// Why there is no sheet.
    failure: Option<String>,
    sheet: Option<Shown>,
    text: Texts,
}

#[derive(Serialize)]
struct Links {
    dashboard: String,
    wrapped: String,
}

/// A link of `components/actions/filters.html`.
#[derive(Serialize)]
struct View {
    label: String,
    href: String,
    active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<String>,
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

/// `asked` if it is one of `choices`, else `usual`.
pub(super) fn known(
    choices: &[(&'static str, &str)],
    asked: Option<&str>,
    usual: &'static str,
) -> &'static str {
    choices
        .iter()
        .find(|(value, _)| Some(*value) == asked)
        .map_or(usual, |(value, _)| *value)
}

impl Picked {
    fn of(asked: &Asked) -> Self {
        Self {
            days: known(&PERIODS, asked.days.as_deref(), USUAL_PERIOD),
            view: known(&VIEWS, asked.view.as_deref(), VIEWS[0].0),
            curve: known(&CURVES, asked.curve.as_deref(), CURVES[0].0),
            drawing: known(&DRAWINGS, asked.drawing.as_deref(), DRAWINGS[0].0),
        }
    }

    fn link(self) -> String {
        query_of(&[
            ("days", self.days),
            ("view", self.view),
            ("curve", self.curve),
            ("drawing", self.drawing),
        ])
    }
}

pub async fn server_sheet(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Response {
    if !is_discord_id(&guild_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let picked = Picked::of(&asked);
    let days = picked.days;
    let sheet = format!("/api/admin/insights/guilds/{guild_id}?days={days}");
    let members = format!("/api/admin/insights/guilds/{guild_id}/members?days={days}");
    let (sheet, members) = tokio::join!(visit.ask_bot_or_say::<Sheet>(&sheet), async {
        if picked.view == MEMBERS {
            Some(visit.ask_bot_or_say::<Answer>(&members).await)
        } else {
            None
        }
    },);
    let (heading, description) = match &sheet {
        Ok(sheet) => headed(sheet),
        Err(_) => (text("cns_server_unknown"), String::new()),
    };
    let console =
        Console::of(&visit.session, PARENT).under(PARENT, "cns_all_servers", heading, description);
    let page = ServerSheet::of(guild_id, sheet, members, picked);
    visit.show(TEMPLATE, &console, "server", &page).await
}

/// The name of the server and what is said under it.
fn headed(sheet: &Sheet) -> (String, String) {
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
    fn of(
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
                .map(|(view, label)| View {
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
            text: texts(TEXTS),
            id,
        }
    }
}

impl Shown {
    fn of(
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
