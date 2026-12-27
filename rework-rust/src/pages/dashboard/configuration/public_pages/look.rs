//! How the public pages look.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    success,
};

use super::{Answer, LOOK, PATH, server_name, show, wrapped::wrapped_for};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use guild_public_pages::{
    self as public_pages,
    formulaires::{BACKGROUNDS, DENSITIES, PublicLook},
};
use tools::{
    answers::route_answers::read_long_answer_or_say,
    forms::{
        form_choices::{Color, SelectOption},
        htmx_forms::{is_from_htmx, saved_form},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const LOOK_FORM: &str = "pages/dashboard/configuration/_public_look_form.html";

pub(super) const PAGES: [(&str, &str); 6] = [
    ("leveling/classement", "pph_page_leveling"),
    ("prestige/classement", "pph_page_prestige"),
    ("clan", "pph_page_clans"),
    ("clan-rpg", "pph_page_clan_rpg"),
    ("rpg", "pph_page_rpg"),
    ("giveaways", "pph_page_giveaways"),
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

/// What `_public_look_form.html` shows.
#[derive(Serialize)]
pub(super) struct Look {
    pub(super) form: PublicLook,
    action: String,
    may_manage: bool,
    colors: Vec<Color>,
    radius_label: String,
    background: String,
    backgrounds: Vec<SelectOption>,
    density: String,
    densities: Vec<SelectOption>,
    text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Rank {
    pub(super) place: u32,
    pub(super) name: String,
    pub(super) score: String,
}

#[derive(Serialize)]
pub(super) struct PublicPage {
    pub(super) label: String,
    pub(super) path: &'static str,
    pub(super) href: String,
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
            let write =
                public_pages::theme::save_theme(visit.engine(), visit.member.clone(), theme);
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
        return Ok(if is_saved {
            saved_form(fragment)
        } else {
            fragment
        });
    }
    let (shell, wrapped) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        wrapped_for(&visit, &request)
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(show(&shell, &visit, request, Some(look), wrapped))
}

impl Look {
    pub(super) async fn around(mut form: PublicLook, visit: &Visit) -> Self {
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
            text: kept_texts(LOOK_TEXTS),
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
