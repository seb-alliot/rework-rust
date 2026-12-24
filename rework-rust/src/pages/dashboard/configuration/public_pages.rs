//! `/dashboard/{guild_id}/public-pages`: how the pages open to everyone look,
//! and where the bot announces the Wrapped.
use runique::{
    error,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use crate::auth::signed_in::SignedIn;
use crate::common::{request::JsonBody, response::Failure};
use crate::discord::{
    bot_rights, permissions,
    server::{self, kind},
};
use crate::formulaires::public_pages::{BACKGROUNDS, DENSITIES, PublicLook, WrappedAnnouncement};
use crate::guild::wrapped::announcement;
use crate::guild::{journal, network::data_server, public_pages};
use crate::pages::dashboard::shared::route_answers::{
    path_with, read_answer, read_long_answer_or_say,
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, Color, SelectOption, keeping},
        htmx_forms::{is_from_htmx, refused, saved},
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/public_pages.html";
const LOOK_FORM: &str = "pages/dashboard/configuration/_public_look_form.html";
const ANNOUNCE_FORM: &str = "pages/dashboard/configuration/_wrapped_announce_form.html";
/// What the templates call the two forms.
const LOOK: &str = "public_look";
const WRAPPED: &str = "wrapped";
const PATH: &str = "/public-pages";

const PAGES: [(&str, &str); 6] = [
    ("leveling/classement", "pph_page_leveling"),
    ("prestige/classement", "pph_page_prestige"),
    ("clan", "pph_page_clans"),
    ("clan-rpg", "pph_page_clan_rpg"),
    ("rpg", "pph_page_rpg"),
    ("giveaways", "pph_page_giveaways"),
];

const TEXTS: &[&str] = &[
    "leveling_public_live_badge",
    "pph_desc",
    "pph_load_error",
    "pph_pages",
    "pph_pages_hint",
    "pph_preview_avg",
    "pph_preview_max",
    "pph_preview_members",
    "pph_preview_subtitle",
    "pph_title",
    "wr_announce_desc",
    "wr_announce_title",
];

const LOOK_TEXTS: &[&str] = &[
    "common_reason_no_permission",
    "pph_background",
    "pph_banner",
    "pph_color_reset",
    "pph_colors_hint",
    "pph_css",
    "pph_css_hint",
    "pph_density",
    "pph_font",
    "pph_glass",
    "pph_identity",
    "pph_image_hint",
    "pph_logo",
    "pph_look",
    "pph_radius",
    "pph_reset",
    "pph_save",
    "pph_saved",
    "pph_site_title",
    "pph_site_title_hint",
    "pph_welcome",
    "pph_welcome_hint",
];

const WRAPPED_TEXTS: &[&str] = &[
    "common_save",
    "wr_announce_channel",
    "wr_announce_channel_desc",
    "wr_announce_msg_body",
    "wr_announce_msg_button",
    "wr_announce_preview",
    "wr_announce_save_error",
    "wr_announce_toggle",
];

/// `/public-theme`, as its route answers it.
#[derive(Deserialize)]
struct Answer {
    /// `None` while the server keeps the usual look.
    theme: Option<Value>,
}

/// Whether and where the bot announces the Wrapped, as its route answers it.
#[derive(Deserialize)]
struct Announce {
    settings: AnnounceSettings,
    announced: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnnounceSettings {
    enabled: bool,
    channel_id: Option<String>,
}

/// What `pages/dashboard/configuration/public_pages.html` shows around its two
/// forms. It has no look when the settings can't be read, and the
/// announcement is kept to the administrators.
#[derive(Serialize)]
struct PublicPages {
    /// The ranking of the preview.
    ranks: Vec<Rank>,
    pages: Vec<PublicPage>,
    text: Texts,
}

/// What `_public_look_form.html` shows.
#[derive(Serialize)]
struct Look {
    form: PublicLook,
    action: String,
    may_manage: bool,
    colors: Vec<Color>,
    radius_label: String,
    background: String,
    backgrounds: Vec<SelectOption>,
    density: String,
    densities: Vec<SelectOption>,
    text: Texts,
}

#[derive(Serialize)]
struct Rank {
    place: u32,
    name: String,
    score: String,
}

#[derive(Serialize)]
struct PublicPage {
    label: String,
    path: &'static str,
    href: String,
}

/// What `_wrapped_announce_form.html` shows.
#[derive(Serialize)]
struct Wrapped {
    form: WrappedAnnouncement,
    action: String,
    note: String,
    title: String,
    is_refused: bool,
    text: Texts,
}

pub async fn public_pages(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let look = async {
        let theme = public_pages::theme::read(visit.engine(), visit.member.clone());
        let Answer { theme } = read_answer(theme).await?;
        let mut form = request.form::<PublicLook>(PublicLook::NAME);
        form.show(&theme.unwrap_or_default());
        Some(Look::around(form, &visit).await)
    };
    let (look, wrapped) = tokio::join!(look, wrapped_for(&visit, &request));
    show(&engine, &visit, request, look, wrapped).await
}

/// `POST /public-pages`
pub async fn save_look(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = request.form::<PublicLook>(PublicLook::NAME);
    let (form, is_saved) = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => {
            let mut form = form.into_form();
            let theme = JsonBody(json!({ "theme": form.theme() }));
            let write = public_pages::theme::write(visit.engine(), visit.member.clone(), theme);
            match read_long_answer_or_say::<Answer>(write).await {
                // What the public pages may not show was left out.
                Ok(Answer { theme }) => {
                    let mut kept = request.form::<PublicLook>(PublicLook::NAME);
                    kept.show(&theme.unwrap_or_default());
                    (kept, true)
                }
                Err(why) => {
                    form.forms_mut().errors.push(why);
                    (form, false)
                }
            }
        }
        Err(form) => (form, false),
    };
    if is_saved && !is_from_htmx(&request.headers) {
        success!(request.notices => text("pph_saved"));
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    let look = Look::around(form, &visit).await;
    if is_from_htmx(&request.headers) {
        let fragment = render_page(request, LOOK_FORM, None, LOOK, &look);
        return Ok(if is_saved { saved(fragment) } else { fragment });
    }
    let wrapped = wrapped_for(&visit, &request).await;
    show(&engine, &visit, request, Some(look), wrapped).await
}

/// `POST /public-pages/wrapped`: each choice is saved as it is made. Refused, the
/// form comes back as it was.
pub async fn save_announcement(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let page = link_to(id, PATH);
    let Some(before) = announce_of(&visit).await else {
        let why = text("wr_announce_save_error");
        let failure = Failure::refused(StatusCode::BAD_GATEWAY, &why);
        return Ok(refused(&request, failure, &page).await);
    };
    let mut sent = request.form::<WrappedAnnouncement>(WrappedAnnouncement::NAME);
    sent.offer(channels_for(&visit, &before).await);
    let is_saved = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => {
            let channel = form.channel();
            let is_open = match &channel {
                Some(channel) if channel_differs(&before, channel) => {
                    may_announce_in(id, channel).await
                }
                _ => true,
            };
            if is_open {
                let data_id = data_server(&engine.db, id).await;
                form.write(&engine.db, &data_id).await?;
                note(&engine, &visit, &form).await;
            }
            is_open
        }
        Err(_) => false,
    };
    if !is_from_htmx(&request.headers) {
        if !is_saved {
            error!(request.notices => text("wr_announce_save_error"));
        }
        return Ok(Redirect::to(&page).into_response());
    }
    let now = if is_saved {
        announce_of(&visit).await.unwrap_or(before)
    } else {
        before
    };
    let mut wrapped = Wrapped::of(now, &visit, &request).await;
    wrapped.is_refused = !is_saved;
    Ok(render_page(request, ANNOUNCE_FORM, None, WRAPPED, &wrapped))
}

async fn note(engine: &AEngine, visit: &Visit, form: &WrappedAnnouncement) {
    let channel = form.channel();
    let action = if form.is_on() {
        "Annonce du Wrapped réglée"
    } else {
        "Annonce du Wrapped désactivée"
    };
    let entry = journal::Entry {
        module: "Wrapped",
        action,
        details: "",
        kind: "Settings",
        channel_id: channel.as_deref(),
    };
    journal::note(&engine.db, &visit.member, entry).await;
}

fn channel_differs(before: &Announce, channel: &str) -> bool {
    before.settings.channel_id.as_deref() != Some(channel)
}

/// Whether the bot may post the announcement, a picture, in `channel_id`.
/// Bot: `describeChannels` of `wrappedAnnounce.ts`.
async fn may_announce_in(guild_id: &str, channel_id: &str) -> bool {
    const NEEDED: [(&str, u128); 3] = [
        ("ViewChannel", permissions::VIEW_CHANNEL),
        ("SendMessages", permissions::SEND_MESSAGES),
        ("AttachFiles", permissions::ATTACH_FILES),
    ];
    let (server, rights) = tokio::join!(server::server(guild_id), bot_rights::on_server(guild_id));
    let Ok(server) = server else {
        return false;
    };
    let (Some(server), Some(rights)) = ((*server).as_ref(), rights) else {
        return false;
    };
    server
        .channel(channel_id)
        .is_some_and(|channel| matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT))
        && rights.lacks_in(server, channel_id, &NEEDED).is_empty()
}

/// `None` for those who aren't administrators.
async fn wrapped_for(visit: &Visit, request: &Page) -> Option<Wrapped> {
    if !visit.member.access.can_manage_settings() {
        return None;
    }
    let announce = announce_of(visit).await?;
    Some(Wrapped::of(announce, visit, request).await)
}

async fn announce_of(visit: &Visit) -> Option<Announce> {
    read_answer(async {
        announcement::read(
            visit.engine(),
            SignedIn(visit.member.session.clone()),
            path_with("guild_id", visit.guild_id())?,
        )
        .await
    })
    .await
}

/// The channels to pick from, as `(id, name)`, the one picked included.
async fn channels_for(visit: &Visit, announce: &Announce) -> Vec<(String, String)> {
    let channels = form_choices::writable_channels(visit).await;
    keeping(
        channels.unwrap_or_default(),
        &[&announce.settings.channel_id],
        "",
    )
    .into_iter()
    .map(|Choice { id, name }| (id, name))
    .collect()
}

async fn server_name(visit: &Visit) -> String {
    let server = server::server(visit.guild_id()).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map(|server| server.name.clone()).unwrap_or_default()
}

/// The whole page.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    look: Option<Look>,
    wrapped: Option<Wrapped>,
) -> Result<Response, Failure> {
    let Some((shell, _)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if let Some(look) = &look {
        request.context.insert(LOOK, look);
    }
    if let Some(wrapped) = &wrapped {
        request.context.insert(WRAPPED, wrapped);
    }
    let page = PublicPages {
        ranks: (1..=3)
            .map(|place| Rank {
                place,
                name: text_with("pph_preview_member", &[("n", &place.to_string())]),
                score: format!("{} XP", (4 - place) * 12_400),
            })
            .collect(),
        pages: PAGES
            .into_iter()
            .map(|(path, label)| PublicPage {
                label: text(label),
                path,
                href: format!("/{}/{path}", visit.guild_id()),
            })
            .collect(),
        text: texts(TEXTS),
    };
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "public",
        &page,
    ))
}

impl Look {
    async fn around(mut form: PublicLook, visit: &Visit) -> Self {
        form.placeholder("siteTitle", &server_name(visit).await);
        let theme = form.theme();
        let picked = |name: &str| theme[name].as_str().unwrap_or_default().to_string();
        let color = |name: &'static str, label, usual| Color {
            name,
            label: text(label),
            value: picked(name),
            usual,
        };
        let [background, density] = ["background", "density"].map(picked);
        let radius = theme["borderRadius"].as_f64().unwrap_or_default();
        Self {
            action: link_to(visit.guild_id(), PATH),
            may_manage: visit.member.access.can_manage_settings(),
            colors: vec![
                color("accentColor", "pph_color_accent", "#818cf8"),
                color("backgroundColor", "pph_color_background", "#09090b"),
                color("cardColor", "pph_color_cards", "#111113"),
                color("textColor", "pph_color_text", "#fafafa"),
            ],
            radius_label: text_with("pph_radius", &[("px", &radius.to_string())]),
            backgrounds: options(&BACKGROUNDS, &background),
            background,
            densities: options(&DENSITIES, &density),
            density,
            text: texts(LOOK_TEXTS),
            form,
        }
    }
}

fn options(choices: &[(&str, &str)], picked: &str) -> Vec<SelectOption> {
    choices
        .iter()
        .map(|(value, label)| SelectOption::of(value, label, *value == picked))
        .collect()
}

impl Wrapped {
    async fn of(announce: Announce, visit: &Visit, request: &Page) -> Self {
        let mut form = request.form::<WrappedAnnouncement>(WrappedAnnouncement::NAME);
        form.offer(channels_for(visit, &announce).await);
        let Announce {
            settings,
            announced,
        } = announce;
        form.add_value("enabled", &settings.enabled.to_string());
        form.add_value(
            "channel_id",
            settings.channel_id.as_deref().unwrap_or_default(),
        );
        Self {
            form,
            action: format!("{}/wrapped", link_to(visit.guild_id(), PATH)),
            note: text(if announced {
                "wr_announce_done"
            } else {
                "wr_announce_when"
            }),
            title: text_with(
                "wr_announce_msg_title",
                &[("guild", &server_name(visit).await)],
            ),
            is_refused: false,
            text: texts(WRAPPED_TEXTS),
        }
    }
}
