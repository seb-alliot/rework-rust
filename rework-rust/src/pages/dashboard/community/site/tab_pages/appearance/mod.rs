//! The look of the site, as `SiteTemplatesCard.svelte`, `SiteAppearance.svelte`,
//! `SiteNavigationEditor.svelte` and `AssetPicker.svelte`: the templates, the
//! theme and its fine settings, the logo, banner and favicon, the free CSS, a
//! preview of the published site, and the menu.
mod fonts_and_preview;
mod look;
mod menu;

use runique::chrono_tz::Tz;
use runique::prelude::Serialize;

use crate::saved::{Asset, Site, SiteState};
use look::{Image, Look, current_look, image};
use menu::{Menu, menu};
use tools::writing::translated_texts::{date_and_time, text, text_with};

pub use menu::new_entry;

/// What `components/site/appearance.html` shows.
#[derive(Serialize)]
pub struct Appearance<'a> {
    templates: Templates,
    look: Look<'a>,
    menu: Menu<'a>,
    assets: Vec<Image>,
}

/// The card that opens the gallery.
#[derive(Serialize)]
struct Templates {
    /// When the template that can still be undone was applied.
    undo_title: Option<String>,
    undo_question: String,
    browse_href: String,
    share_href: String,
}

/// The appearance tab of `site`, at the address `here`; `assets`: its library.
pub fn appearance<'a>(
    state: &'a SiteState,
    site: &'a Site,
    assets: Vec<Asset>,
    here: &str,
    zone: &Tz,
) -> Appearance<'a> {
    Appearance {
        templates: templates(site, here, zone),
        look: current_look(state, site),
        menu: menu(state, site),
        assets: assets.into_iter().map(image).collect(),
    }
}

fn templates(site: &Site, here: &str, zone: &Tz) -> Templates {
    let undo_title = site.settings.template_undo().map(|applied_at| {
        let date = applied_at
            .map(|at| date_and_time(&at, zone))
            .unwrap_or_default();
        text_with("ste_gal_undo_banner", &[("date", &date)])
    });
    Templates {
        undo_title,
        undo_question: [
            text("ste_gal_undo_title"),
            String::new(),
            text("ste_gal_undo_desc"),
            String::new(),
            format!("• {}", text("ste_gal_undo_impact_pages")),
            format!("• {}", text("ste_gal_undo_impact_theme")),
        ]
        .join("\n"),
        browse_href: format!("{here}?gallery=1"),
        share_href: format!("{here}?gallery=share"),
    }
}
