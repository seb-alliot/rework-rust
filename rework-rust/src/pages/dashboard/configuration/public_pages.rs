//! `/dashboard/{guild_id}/public-pages`: how the pages open to everyone look,
//! and where the bot announces the Wrapped.
use runique::prelude::*;

use crate::auth::signed_in::SignedIn;
use crate::common::response::Failure;
use crate::guild::public_pages;
use crate::guild::wrapped::announcement;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        form_choices::{self, Choice, Color, SelectOption, keeping},
        member_visit::Visit,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/public_pages.html";
const PATH: &str = "/public-pages";
/// What the pages have until the server picks a radius.
const USUAL_RADIUS: i64 = 14;

/// Those the dashboard ships (`apps/dashboard/src/lib/publicTheme.ts`).
const FONTS: [&str; 4] = ["Inter", "Outfit", "Manrope", "JetBrains Mono"];
/// The first is what the pages have until the server picks another.
const BACKGROUNDS: [(&str, &str); 3] = [
    ("plain", "pph_bg_plain"),
    ("grid", "pph_bg_grid"),
    ("glow", "pph_bg_glow"),
];
const DENSITIES: [(&str, &str); 2] = [
    ("comfortable", "pph_density_comfortable"),
    ("compact", "pph_density_compact"),
];

const PAGES: [(&str, &str); 6] = [
    ("leveling/classement", "pph_page_leveling"),
    ("prestige/classement", "pph_page_prestige"),
    ("clan", "pph_page_clans"),
    ("clan-rpg", "pph_page_clan_rpg"),
    ("rpg", "pph_page_rpg"),
    ("giveaways", "pph_page_giveaways"),
];

const TEXTS: &[&str] = &[
    "common_reason_no_permission",
    "leveling_public_live_badge",
    "pph_background",
    "pph_banner",
    "pph_color_reset",
    "pph_colors_hint",
    "pph_css",
    "pph_css_hint",
    "pph_density",
    "pph_desc",
    "pph_font",
    "pph_font_default",
    "pph_glass",
    "pph_identity",
    "pph_image_hint",
    "pph_load_error",
    "pph_logo",
    "pph_look",
    "pph_pages",
    "pph_pages_hint",
    "pph_preview_avg",
    "pph_preview_max",
    "pph_preview_members",
    "pph_preview_subtitle",
    "pph_radius",
    "pph_reset",
    "pph_save",
    "pph_site_title",
    "pph_site_title_hint",
    "pph_title",
    "pph_welcome",
    "pph_welcome_hint",
    "wr_announce_channel",
    "wr_announce_channel_auto",
    "wr_announce_channel_desc",
    "wr_announce_desc",
    "wr_announce_msg_body",
    "wr_announce_msg_button",
    "wr_announce_preview",
    "wr_announce_save_error",
    "wr_announce_title",
    "wr_announce_toggle",
];

/// `/public-theme`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    /// `None` while the server keeps the usual look.
    theme: Option<Theme>,
}

/// Empty where the server picked nothing.
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Theme {
    site_title: String,
    logo_url: String,
    banner_url: String,
    welcome_text: String,
    accent_color: String,
    background_color: String,
    card_color: String,
    text_color: String,
    font_family: String,
    border_radius: Option<i64>,
    background: String,
    density: String,
    glass: bool,
    custom_css: String,
}

/// `/api/user/wrapped/guilds/{guild_id}/announce`, as the bot answers it.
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

/// What `pages/dashboard/configuration/public_pages.html` shows.
#[derive(Serialize)]
struct PublicPages {
    /// `None` when the bot doesn't answer.
    look: Option<Look>,
    may_manage: bool,
    pages: Vec<PublicPage>,
    /// Kept to the administrators.
    wrapped: Option<Wrapped>,
    text: Texts,
}

#[derive(Serialize)]
struct Look {
    colors: Vec<Color>,
    fonts: [&'static str; 4],
    radius: i64,
    radius_label: String,
    background: String,
    backgrounds: Vec<SelectOption>,
    density: String,
    densities: Vec<SelectOption>,
    /// The ranking of the preview.
    ranks: Vec<Rank>,
    theme: Theme,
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

#[derive(Serialize)]
struct Wrapped {
    is_on: bool,
    channel_id: String,
    channels: Vec<Choice>,
    note: String,
    title: String,
}

pub async fn public_pages(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let may_manage = visit.member.access.can_manage_settings();
    let id = visit.guild_id();
    let announce = async {
        if !may_manage {
            return None;
        }
        read_answer::<Announce>(async {
            announcement::read(
                visit.engine(),
                SignedIn(visit.member.session.clone()),
                path_with("guild_id", id)?,
            )
            .await
        })
        .await
    };
    let (shell, answer, announce, channels) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(public_pages::theme::read(
            visit.engine(),
            visit.member.clone()
        )),
        announce,
        form_choices::writable_channels(&visit),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = PublicPages {
        look: answer.map(|answer| Look::of(answer.theme.unwrap_or_default())),
        may_manage,
        pages: PAGES
            .into_iter()
            .map(|(path, label)| PublicPage {
                label: text(label),
                path,
                href: format!("/{id}/{path}"),
            })
            .collect(),
        wrapped: announce.map(|announce| Wrapped::of(announce, channels, &shell)),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "public", &page).await)
}

impl Look {
    fn of(theme: Theme) -> Self {
        let color = |name, label, value: &str, usual| Color {
            name,
            label: text(label),
            value: value.to_string(),
            usual,
        };
        let radius = theme.border_radius.unwrap_or(USUAL_RADIUS);
        let background = or_first(&theme.background, &BACKGROUNDS);
        let density = or_first(&theme.density, &DENSITIES);
        Self {
            colors: vec![
                color(
                    "accentColor",
                    "pph_color_accent",
                    &theme.accent_color,
                    "#818cf8",
                ),
                color(
                    "backgroundColor",
                    "pph_color_background",
                    &theme.background_color,
                    "#09090b",
                ),
                color("cardColor", "pph_color_cards", &theme.card_color, "#111113"),
                color("textColor", "pph_color_text", &theme.text_color, "#fafafa"),
            ],
            fonts: FONTS,
            radius,
            radius_label: text_with("pph_radius", &[("px", &radius.to_string())]),
            backgrounds: options(&BACKGROUNDS, &background),
            background,
            densities: options(&DENSITIES, &density),
            density,
            ranks: (1..=3)
                .map(|place| Rank {
                    place,
                    name: text_with("pph_preview_member", &[("n", &place.to_string())]),
                    score: format!("{} XP", (4 - place) * 12_400),
                })
                .collect(),
            theme,
        }
    }
}

fn or_first(picked: &str, choices: &[(&str, &str)]) -> String {
    if picked.is_empty() {
        choices[0].0.to_string()
    } else {
        picked.to_string()
    }
}

fn options(choices: &[(&str, &str)], picked: &str) -> Vec<SelectOption> {
    choices
        .iter()
        .map(|(value, label)| SelectOption {
            value: value.to_owned().to_string(),
            label: text(label),
            picked: *value == picked,
        })
        .collect()
}

impl Wrapped {
    fn of(announce: Announce, channels: Option<Vec<Choice>>, shell: &Shell) -> Self {
        let Announce {
            settings,
            announced,
        } = announce;
        Self {
            is_on: settings.enabled,
            channels: keeping(channels.unwrap_or_default(), &[&settings.channel_id], ""),
            channel_id: settings.channel_id.unwrap_or_default(),
            note: text(if announced {
                "wr_announce_done"
            } else {
                "wr_announce_when"
            }),
            title: text_with("wr_announce_msg_title", &[("guild", shell.server_name())]),
        }
    }
}
