//! `/dashboard/{guild_id}/fun`: the channels where the bot plays with the
//! members. The riddle being written is in the address (`?new=1`, `?edit={id}`).
mod bot_answers;
mod forms;
mod game_list;
mod games;
mod page_texts;
mod routes;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base_web::response::Failure;
use bot_answers::{Answer, Riddles};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use forms::{Form, RiddlesTab};
use games::{Overview, Status};
use guild_fun::{self as fun, emoji_riddles};
use page_texts::TEXTS;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    figures::measures::PageTab,
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};

pub use routes::routes;
pub use writes::{
    add_riddle, change_riddle, remove_riddle, restart, save_settings, switch_given_riddles,
};

const TEMPLATE: &str = "pages/dashboard/community/game_channels.html";

/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_game_channels_content.html";

const PATH: &str = "/fun";

const MODULE: &str = "fun";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Riddles,
    Settings,
}

impl Tab {
    const ALL: [(Self, &str, &str, &str); 3] = [
        (Self::Overview, "", "fun_tab_overview", "gamepad-2"),
        (Self::Riddles, "riddles", "fun_tab_riddles", "puzzle"),
        (Self::Settings, "settings", "fun_tab_settings", "settings"),
    ];

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        format!("{PATH}/{name}").trim_end_matches('/').to_string()
    }
}

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// What `pages/dashboard/community/game_channels.html` shows: the tab that isn't `None`.
#[derive(Serialize)]
struct FunPage {
    is_off: bool,
    module: PageModule,
    tabs: [PageTab; 3],
    /// Where the forms go.
    address: String,
    may_manage: bool,
    settings: String,
    is_answered: bool,
    /// Beside every tab, when the bot answers.
    status: Option<Status>,
    overview: Option<Overview>,
    riddles: Option<RiddlesTab>,
    form: Option<Form>,
    /// For the form of a riddle. Their panel stays in the page as the tabs change.
    emojis: Emojis,
    text: Texts,
}

pub async fn fun(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<AskedTab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab.ok().and_then(|Path(AskedTab { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &tab.unwrap_or_default(), &asked).await
}

/// The tab `name` of the page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((tab, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, answer, channels, riddles) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(fun::read(visit.engine(), visit.member.clone())),
        server_choices::writable_channels(visit),
        async {
            if tab != Tab::Riddles {
                return None;
            }
            let read = emoji_riddles::read(visit.engine(), visit.member.clone());
            read_answer::<Riddles>(read).await
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let channels = channels.unwrap_or_default();
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let mut page = FunPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        tabs: Tab::ALL.map(|(each, _, label, icon)| PageTab {
            label: text(label),
            icon,
            href: link_to(id, &each.path()),
            active: each == tab,
        }),
        may_manage,
        settings: link_to(id, &Tab::Settings.path()),
        is_answered: match tab {
            Tab::Riddles => answer.is_some() && riddles.is_some(),
            _ => answer.is_some(),
        },
        status: None,
        overview: None,
        riddles: None,
        form: None,
        emojis: Emojis::of(id),
        text: texts(TEXTS),
        address: link_to(id, PATH),
    };
    if let Some(Answer {
        config,
        game_state,
        rewards_per_day,
    }) = answer
    {
        page.status = Some(Status::of(&config, &channels));
        match tab {
            Tab::Overview => {
                let players = [
                    &game_state.counting_last_user_id,
                    &game_state.word_chain_last_user_id,
                    &game_state.one_word_story_last_user_id,
                ];
                let ids: Vec<_> = players.into_iter().flatten().map(String::as_str).collect();
                let names = named_members::members(visit, &ids).await;
                page.overview = Some(Overview::of(&config, &game_state, &channels, &names));
            }
            Tab::Riddles => {
                page.riddles = riddles.map(|riddles| {
                    let address = link_to(id, &Tab::Riddles.path());
                    RiddlesTab::of(riddles, &config, asked, address, may_manage)
                });
            }
            Tab::Settings => page.form = Some(Form::of(config, channels, rewards_per_day)),
        }
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        MODULE,
        &page,
    ))
}
