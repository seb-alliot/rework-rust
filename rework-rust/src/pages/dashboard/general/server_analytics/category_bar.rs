//! The bar of the categories and their views.
use runique::prelude::*;

use crate::{
    sections::{Place, SECTIONS, Section},
    tools::filters::Settings,
};
use pages_core::dashboard::shared::{page::page_links::link_to, writing::translated_texts::text};

#[derive(Serialize)]
pub(super) struct Bar {
    pub(super) tabs: Vec<Category>,
    pub(super) more: Vec<Category>,
    /// « Plus », or the name of the category it holds when open.
    pub(super) more_label: String,
    /// The same on a phone, where the wide categories are under it too.
    pub(super) more_label_phone: String,
    pub(super) more_active: bool,
    pub(super) more_active_phone: bool,
    pub(super) elsewhere: Vec<Link>,
}

#[derive(Serialize)]
pub(super) struct Category {
    pub(super) label: String,
    pub(super) href: String,
    pub(super) active: bool,
    pub(super) locked: bool,
    /// Under « Plus » on a phone only.
    pub(super) is_wide: bool,
}

#[derive(Serialize)]
pub(super) struct Link {
    pub(super) label: String,
    pub(super) href: String,
}

/// What a locked view brings, and the example to see it.
#[derive(Serialize)]
pub(super) struct Locked {
    pub(super) title: String,
    pub(super) text: String,
    pub(super) example: String,
    pub(super) offers: String,
}

impl Bar {
    pub(super) fn of(
        settings: &Settings,
        current: &Section,
        is_locked: &dyn Fn(&str) -> bool,
        guild_id: &str,
    ) -> Self {
        let category = |section: &Section| Category {
            label: text(section.label),
            href: settings.href(section.views[0].id, &[]),
            active: section.id == current.id,
            locked: section.views.iter().all(|view| is_locked(view.id)),
            is_wide: section.place == Place::Wide,
        };
        let more_label = if current.place == Place::More {
            text(current.label)
        } else {
            text("anx_nav_more")
        };
        let more_label_phone = if current.place == Place::Main {
            text("anx_nav_more")
        } else {
            text(current.label)
        };
        Self {
            more_label_phone,
            more_active_phone: current.place != Place::Main,
            tabs: SECTIONS
                .iter()
                .filter(|section| section.place != Place::More)
                .map(category)
                .collect(),
            more: SECTIONS
                .iter()
                .filter(|section| section.place != Place::Main)
                .map(category)
                .collect(),
            more_label,
            more_active: current.place == Place::More,
            elsewhere: vec![
                Link {
                    label: text("nav_pulse"),
                    href: link_to(guild_id, "/pulse"),
                },
                Link {
                    label: text("nav_invitations"),
                    href: link_to(guild_id, "/invitations"),
                },
            ],
        }
    }
}
