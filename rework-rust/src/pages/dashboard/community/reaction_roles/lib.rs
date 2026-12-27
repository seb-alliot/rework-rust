//! `/dashboard/{guild_id}/reaction-roles`, as `ReactionRoles.svelte`: the
//! messages with buttons that give a role to who clicks them.
//!
//! The menu being written is in the address: `?new=1`, `?preset={key}`,
//! `?edit={id}` or `?copy={id}`.
mod activity_roles;
mod cards;
mod form;
mod routes;
mod rules;
mod saved;
mod texts;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

pub use self::activity_roles::{preview_rule, remove_rule, save_rule};
pub use self::writes::{change_menu, new_button, publish};
use self::{
    activity_roles::ActivityRoles,
    cards::Card,
    form::{Form, Source},
    rules::{Known, Role},
    saved::{MenusAnswer, PresetAnswer},
};
use base_discord::server_content::channel_lists as channels;
use base_discord::server_content::server::{self, Server};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use guild_reaction_roles::{menus, presets};
use tools::{
    answers::route_answers::{path_with, read_answer},
    discord::emojis::Emojis,
    forms::{form_choices, htmx_forms::is_from_htmx},
    page::page_links::{link_to, query_of},
    writing::translated_texts::{Texts, number, text, text_with, texts},
};

const TEMPLATE: &str = "pages/dashboard/community/reaction_roles.html";
/// What the forms change.
const PART: &str = "pages/dashboard/community/_reaction_roles_content.html";
const PATH: &str = "/reaction-roles";
const MODULE: &str = "reaction_roles";
/// The workflows give a role on an emoji reaction: this page only has buttons.
const WORKFLOWS: &str = "workflows";

/// The menus the bot has ready: key, name, what it is for, icon.
const PRESETS: [(&str, &str, &str, &str); 3] = [
    (
        "colors",
        "reaction_roles_preset_colors",
        "reaction_roles_preset_colors_desc",
        "palette",
    ),
    (
        "pronouns",
        "reaction_roles_preset_pronouns",
        "reaction_roles_preset_pronouns_desc",
        "user",
    ),
    (
        "notifications",
        "reaction_roles_preset_notifications",
        "reaction_roles_preset_notifications_desc",
        "bell",
    ),
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    preset: Option<String>,
    edit: Option<String>,
    copy: Option<String>,
}

/// What `pages/dashboard/community/reaction_roles.html` shows.
#[derive(Serialize)]
struct ReactionRolesPage {
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    here: String,
    /// None while the module is off.
    activity: Option<ActivityRoles>,
    heading: String,
    /// None when it can't be read.
    cards: Option<Vec<Card>>,
    presets: Vec<PresetLink>,
    new_href: String,
    /// Where a role on an emoji reaction is made, for who may write workflows.
    workflows: Option<String>,
    form: Option<Form>,
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
struct PresetLink {
    label: String,
    description: String,
    icon: &'static str,
    href: String,
}

pub async fn reaction_roles(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked).await
}

/// The whole page, or its part alone when htmx asks.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let (shell, answer, server) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<MenusAnswer>(menus::read(visit.engine(), visit.member.clone())),
        server::server(visit.guild_id()),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let manages = visit.member.access.can_manage_settings();
    let may_manage = manages || state.may_configure(MODULE);
    let here = link_to(id, PATH);
    let server = server.ok();
    let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
    let mut answer = answer;
    let known = Known {
        roles: server.map(roles).unwrap_or_default(),
        channels: server
            .map(|server| {
                channels::writable(server)
                    .iter()
                    .map(form_choices::with_sign)
                    .collect()
            })
            .unwrap_or_default(),
        access: answer.as_ref().and_then(|answer| answer.bot_role_access),
        counts: answer
            .as_mut()
            .map(|answer| std::mem::take(&mut answer.member_counts))
            .unwrap_or_default(),
    };
    let menus = answer.as_ref().map(|answer| answer.menus.as_slice());
    let find = |id: &Option<String>| {
        let id = id.as_deref()?;
        menus?.iter().find(|menu| menu.id == id)
    };
    let preset = match asked.preset.as_deref() {
        Some(key) if may_manage && PRESETS.iter().any(|(known, ..)| *known == key) => {
            let answer = read_answer::<PresetAnswer>(async {
                let key = path_with("key", key)?;
                Ok::<_, Failure>(presets::read(visit.engine(), visit.member.clone(), key).await)
            });
            Some(answer.await.and_then(|answer| answer.preset))
        }
        _ => None,
    };
    let source = if let Some(menu) = find(&asked.edit) {
        Some(Source::Edited(menu))
    } else if let Some(menu) = find(&asked.copy) {
        Some(Source::Copied(menu))
    } else if let Some(preset) = &preset {
        Some(Source::Preset(preset.as_ref()))
    } else {
        asked.new.is_some().then_some(Source::Blank)
    };
    let form = source
        .filter(|_| may_manage && menus.is_some())
        .map(|source| form::form(&source, &known, &here));
    let is_off = state.is_off(MODULE);
    let activity = if is_off {
        None
    } else {
        Some(ActivityRoles::load(visit, may_manage).await)
    };
    let page = ReactionRolesPage {
        is_off,
        activity,
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage,
        heading: text_with(
            "reaction_roles_deployed_panels",
            &[("n", &number(menus.map_or(0, <[_]>::len) as i64))],
        ),
        cards: answer.map(|answer| {
            let statuses = answer.message_statuses;
            let is_missing = |id: &str| statuses.get(id).is_some_and(|status| status == "missing");
            let menus = answer.menus.into_iter();
            menus
                .map(|menu| {
                    let is_missing = is_missing(&menu.id);
                    cards::card(menu, is_missing, &known, &here)
                })
                .collect()
        }),
        presets: PRESETS
            .iter()
            .map(|(key, label, description, icon)| PresetLink {
                label: text(label),
                description: text(description),
                icon,
                href: format!("{here}{}", query_of(&[("preset", key)])),
            })
            .collect(),
        new_href: format!("{here}?new=1"),
        workflows: (manages || state.may_configure(WORKFLOWS))
            .then(|| link_to(id, "/triggers?template=reaction-role")),
        emojis: may_manage.then(|| Emojis::of(id)),
        form,
        here,
        text: texts(texts::TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "roles", &page))
}

/// The roles the staff may pick, the highest first: neither the one everybody
/// has nor those of an integration, as the bot's `discordRoles`.
fn roles(server: &Server) -> Vec<Role> {
    let mut roles: Vec<Role> = server
        .roles
        .iter()
        .filter(|role| !server.is_everyone(role) && !role.managed)
        .map(|role| Role {
            id: role.id.clone(),
            name: role.name.clone(),
            position: role.position,
        })
        .collect();
    roles.sort_by_key(|role| std::cmp::Reverse(role.position));
    roles
}
