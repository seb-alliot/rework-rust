//! `/dashboard/{guild_id}/giveaways`: contests the members join in one click
//! and the bot draws the winners of. `/modeles` keeps contests ready under a
//! name; `/configuration` says who runs them, who may join and what the
//! announcement looks like. `?participants={id}` opens the list of those who entered a
//! contest.
mod contests;
mod entrants;
mod form_choices;
mod known;
mod routes;
mod saved;
mod templates;
mod texts;
mod writes;

pub use routes::routes;
use runique::chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base_settings::SETTINGS;
use base_web::response::Failure;
use contests::Card;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use entrants::{EntrantsAsked, EntrantsWindow};
use form_choices::Choices;
use guild_giveaways::{self as giveaways, prize_items, saved_settings};
use known::{Known, Said};
use saved::{Contest, Contests, Items, Presets, SavedSettings, Templates};
use templates::{Row, Saved};
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, text_with, texts},
};
pub use writes::{
    add_template, apply_saved, change_contest, change_entrant, change_template, launch, new_bonus,
    remove_saved, remove_template, rename_saved, save_settings,
};

const TEMPLATE: &str = "pages/dashboard/community/giveaways.html";
/// What the tabs and the forms change.
const PART: &str = "pages/dashboard/community/_giveaways_content.html";
const PATH: &str = "/giveaways";
const MODULE: &str = "giveaways";

#[derive(Deserialize)]
pub struct Asked {
    tab: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Contests,
    Templates,
    Settings,
}

impl Tab {
    /// Each with its name in the address, its label and its icon.
    const ALL: [(Tab, &'static str, &'static str, &'static str); 3] = [
        (Tab::Contests, "concours", "giv_tab_giveaways", "sparkles"),
        (Tab::Templates, "modeles", "giv_tab_templates", "copy"),
        (Tab::Settings, "configuration", "giv_tab_config", "settings"),
    ];

    /// The tab the address names, among those open to the member; the contests
    /// for any other.
    fn asked(name: Option<&str>, may_manage: bool, may_set: bool) -> Self {
        let named = Self::ALL.iter().find(|(_, tab, ..)| name == Some(*tab));
        match named.map(|(tab, ..)| *tab) {
            Some(Tab::Templates) if may_manage => Tab::Templates,
            Some(Tab::Settings) if may_set => Tab::Settings,
            _ => Tab::Contests,
        }
    }
}

/// What `pages/dashboard/community/giveaways.html` shows.
#[derive(Serialize)]
struct GiveawaysPage {
    is_off: bool,
    module: PageModule,
    /// Empty for who doesn't run the contests.
    tabs: Vec<PageTab>,
    /// Runs the contests: an administrator of the dashboard, or a role the
    /// settings name.
    may_manage: bool,
    /// Who runs them is a setting of the server: administrators only.
    may_set: bool,
    /// Where its forms are sent.
    address: String,
    /// Read without an account.
    public_address: String,
    shown: Shown,
    /// Who entered the contest asked for.
    entrants: Option<EntrantsWindow>,
    known: Known,
    said: Said,
    choices: Choices,
    emojis: Emojis,
    text: Texts,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "lowercase")]
enum Shown {
    Contests(ContestList),
    Templates(Vec<Row>),
    Settings(Settings),
}

impl Shown {
    fn in_tab(
        tab: Tab,
        contests: Vec<Contest>,
        known: &Known,
        files: &MemberFiles<'_>,
        zone: &Tz,
    ) -> Self {
        match tab {
            Tab::Contests => Self::Contests(ContestList {
                title: text_with("giv_list_title", &[("count", &contests.len().to_string())]),
                cards: contests
                    .into_iter()
                    .map(|contest| Card::of(contest, &known.channels, files, zone))
                    .collect(),
            }),
            Tab::Templates => {
                // Until the bot says its own look, the settings in place stand in.
                let of_the_bot = if known.of_the_bot.is_null() {
                    &known.config
                } else {
                    &known.of_the_bot
                };
                Self::Templates(templates::rows(
                    &known.templates,
                    &known.channels,
                    of_the_bot,
                ))
            }
            Tab::Settings => Self::Settings(Settings {
                bonus: bonus(known),
                saved: templates::saved_templates(&known.presets, &known.templates, zone),
            }),
        }
    }
}

#[derive(Serialize)]
struct ContestList {
    title: String,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Settings {
    bonus: Vec<Bonus>,
    saved: Vec<Saved>,
}

/// A role whose members have more chances.
#[derive(Serialize)]
struct Bonus {
    role_id: String,
    name: String,
    weight: i64,
}

pub async fn giveaways(
    Extension(engine): Extension<AEngine>,
    asked: Result<Path<Asked>, PathRejection>,
    window: Result<Query<EntrantsAsked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = asked.ok().and_then(|Path(Asked { tab })| tab);
    let Query(window) = window.unwrap_or_default();
    show(
        &engine,
        &visit,
        request,
        &asked.unwrap_or_default(),
        &window,
    )
    .await
}

/// The tab `name` with the `window` asked over it: the whole page, or its part alone when
/// htmx asks.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    window: &EntrantsAsked,
) -> Result<Response, Failure> {
    let (shell, zone, contests, settings, templates, presets, items, channels, roles) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        visit.timezone(engine),
        read_answer::<Contests>(giveaways::listing::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<SavedSettings>(giveaways::settings::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Templates>(giveaways::templates::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Presets>(saved_settings::read(visit.engine(), visit.member.clone())),
        read_answer::<Items>(prize_items::read(visit.engine(), visit.member.clone())),
        server_choices::text_channels(visit),
        server_choices::roles(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let may_set = visit.member.access.can_manage_settings();
    let (contests, runs_them) = contests.map_or((Vec::new(), false), |answer| {
        (answer.giveaways, answer.can_manage.as_bool() == Some(true))
    });
    let may_manage = runs_them || may_set || state.may_configure(MODULE);
    let tab = Tab::asked(Some(name), may_manage, may_set);
    let address = link_to(visit.guild_id(), PATH);
    let known = Known::of(known::From {
        saved: settings,
        templates: templates.map_or_else(Vec::new, |answer| answer.templates),
        presets: presets.map_or_else(Vec::new, |answer| answer.presets),
        items: items.map_or_else(Vec::new, |answer| answer.items),
        roles: roles.unwrap_or_default(),
        channels: channels.unwrap_or_default(),
        host: visit.member.session.username.clone(),
        server: state.guild_name.clone(),
        zone,
    });
    let files = MemberFiles::of(visit, &state);
    let entrants = match window.contest(&contests) {
        Some(contest) if tab == Tab::Contests && !state.is_off(MODULE) => {
            Some(window.window(visit, &files, contest).await)
        }
        _ => None,
    };
    let shown = Shown::in_tab(tab, contests, &known, &files, &zone);
    let page = GiveawaysPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        tabs: Tab::ALL
            .into_iter()
            .filter(|(each, ..)| may_manage && (*each != Tab::Settings || may_set))
            .map(|(each, name, label, icon)| PageTab {
                label: text(label),
                icon,
                href: if each == Tab::Contests {
                    address.clone()
                } else {
                    format!("{address}/{name}")
                },
                active: each == tab,
            })
            .collect(),
        may_manage,
        may_set,
        address,
        public_address: format!("{}/{}{PATH}", SETTINGS.dashboard_url, visit.guild_id()),
        shown,
        entrants,
        known,
        said: Said::all(),
        choices: Choices::all(),
        emojis: Emojis::of(visit.guild_id()),
        text: texts(texts::TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "giveaways",
        &page,
    ))
}

/// The roles with more chances, named; a role Discord no longer lists keeps
/// its line.
fn bonus(known: &Known) -> Vec<Bonus> {
    let entries = known.config["bonusEntries"].as_array();
    entries
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let role_id = entry["roleId"].as_str()?;
            let role = known.roles.iter().find(|role| role.id == role_id);
            Some(Bonus {
                role_id: role_id.to_string(),
                name: role.map_or_else(
                    || format!("@{}", text("giv_preview_role_fallback")),
                    |role| role.name.clone(),
                ),
                weight: entry["weight"].as_i64().unwrap_or(2),
            })
        })
        .collect()
}
