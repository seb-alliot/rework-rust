//! The views kept under a name, and what the address of the page takes from them.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{
    PATH, VIEWS_PATH,
    address::{Address, Length, Source, View},
    filter_menus::chips,
    presets,
    server_names::ServerNames,
};
use base_web::public_address::api_url;
use base_writing::{format::iso_date, sent_values::date_in};
use guild_discord_logs::journal::{
    periods::midnight,
    saved_views::{NewView, SavedFilters, SavedPeriod, SavedView, ViewChanges},
};
use tools::{
    page::page_links::{link_to, query_of},
    writing::{
        clock::{Clock, read_day, short_day},
        translated_texts::{text, text_with},
    },
};

/// The view as it is kept, for the member who reads the page.
pub struct KeptView {
    pub saved: SavedView,
    pub view: View,
}

/// As `logs_views_menu` of `components/logs/saved_views.html` takes them.
#[derive(Serialize)]
pub struct ViewsMenu {
    label: String,
    is_modified: bool,
    groups: Vec<ViewGroup>,
    new_address: String,
    update: Option<ViewUpdate>,
    link: String,
}

#[derive(Serialize)]
struct ViewGroup {
    title: String,
    items: Vec<ShownView>,
}

#[derive(Serialize)]
struct ShownView {
    name: String,
    address: String,
    is_on: bool,
    is_linked: bool,
    owner: Option<String>,
    link: String,
    link_label: String,
    link_copied: String,
}

#[derive(Serialize)]
struct ViewUpdate {
    address: String,
    label: String,
    saved: String,
}

/// As `log_view_creation` takes it.
#[derive(Serialize)]
pub struct ViewCreation {
    address: String,
    context: String,
    /// The address already holds it all.
    state: [(); 0],
    keep_day: Option<String>,
    is_shareable: bool,
}

impl KeptView {
    pub fn of(saved: SavedView, clock: &Clock) -> Self {
        let source = Source::of_key(&saved.source).unwrap_or(Source::Staff);
        let date = |written: &Option<String>| date_in(written.as_deref()?).map(|at| at.and_utc());
        let period = &saved.period;
        // The end is the midnight after the last day.
        let last = date(&period.to).map(|to| clock.date(&(to - TimeDelta::seconds(1))));
        let first = date(&period.from).map(|from| clock.date(&from));
        Self {
            view: View {
                source,
                length: Length::of(&period.preset, first, last),
                preset: presets::asked(source, &saved.preset),
                who: saved.filters.who.clone(),
                modules: saved.filters.module.clone(),
                channels: saved.filters.channel.clone(),
                search: saved.filters.q.clone(),
                day: saved.day.clone(),
            },
            saved,
        }
    }

    pub fn address(&self) -> Address {
        Address {
            view: self.view.clone(),
            is_by_team: false,
            kept_id: self.saved.id.clone(),
        }
    }

    fn show(&self, address: &Address, is_theirs: bool, guild_id: &str) -> ShownView {
        let page = self.address().to(guild_id, PATH, &[]);
        let link = match &self.saved.share_token {
            Some(token) => format!(
                "{}{}{}",
                api_url(),
                link_to(guild_id, PATH),
                query_of(&[("view", token)])
            ),
            None => format!("{}{}", api_url(), {
                let mut plain = self.address();
                plain.kept_id.clear();
                plain.to(guild_id, PATH, &[])
            }),
        };
        let named = |name: &str| text_with(name, &[("name", &self.saved.name)]);
        ShownView {
            name: self.saved.name.clone(),
            address: page,
            is_on: self.saved.id == address.kept_id,
            is_linked: self.saved.visibility == "link",
            owner: (!is_theirs).then(|| self.saved.owner_name.clone()),
            link,
            link_label: named("lgj_copy_view_link_named"),
            link_copied: named("lgj_view_link_copied"),
        }
    }
}

impl ViewsMenu {
    pub fn of(views: &[KeptView], address: &Address, user_id: &str, guild_id: &str) -> Self {
        let current = views.iter().find(|kept| kept.saved.id == address.kept_id);
        let is_modified = current.is_some_and(|kept| kept.view != address.view);
        let is_theirs = |kept: &&KeptView| kept.saved.owner_id == user_id;
        let group = |title: &str, theirs: bool| ViewGroup {
            title: text(title),
            items: views
                .iter()
                .filter(|kept| is_theirs(kept) == theirs)
                .map(|kept| kept.show(address, theirs, guild_id))
                .collect(),
        };
        let groups = [
            group("lgj_views_mine", true),
            group("lgj_views_shared", false),
        ];
        let is_whole = !address.view.is_filtered() && address.view.length == Length::Week;
        let update = current.filter(|kept| is_modified && is_theirs(kept));
        Self {
            label: match current {
                Some(kept) => kept.saved.name.clone(),
                None if is_whole => text("lgj_view_all"),
                None => text("lgj_view_unsaved"),
            },
            is_modified,
            groups: groups
                .into_iter()
                .filter(|group| !group.items.is_empty())
                .collect(),
            new_address: address.to(guild_id, &format!("{VIEWS_PATH}/new"), &[]),
            update: update.map(|kept| ViewUpdate {
                address: address.to(guild_id, &format!("{VIEWS_PATH}/{}", kept.saved.id), &[]),
                label: text_with("lgj_view_update", &[("name", &kept.saved.name)]),
                saved: text_with("lgj_view_updated", &[("name", &kept.saved.name)]),
            }),
            link: format!("{}{}", api_url(), address.to(guild_id, PATH, &[])),
        }
    }
}

impl ViewCreation {
    pub fn of(address: &Address, names: &ServerNames) -> Self {
        let filters: Vec<String> = chips(address, names)
            .into_iter()
            .map(|chip| chip.label)
            .collect();
        let day = address.view.day.as_deref().and_then(read_day);
        Self {
            address: address.to(&names.names.guild_id, VIEWS_PATH, &[]),
            context: if filters.is_empty() {
                text("lgj_no_filter")
            } else {
                filters.join(" · ")
            },
            state: [],
            keep_day: day.map(|day| text_with("lgj_view_keep_day", &[("day", &short_day(day))])),
            is_shareable: true,
        }
    }
}

fn kept_filters(view: &View) -> SavedFilters {
    SavedFilters {
        who: view.who.clone(),
        module: view.modules.clone(),
        channel: view.channels.clone(),
        q: view.search.clone(),
    }
}

fn kept_period(length: Length, clock: &Clock) -> SavedPeriod {
    let at = |day| Some(iso_date(&midnight(day, &clock.zone).naive_utc()));
    let (from, to) = match length {
        Length::Between(from, to) => (at(from), at(to.succ_opt().unwrap_or(to))),
        _ => (None, None),
    };
    SavedPeriod {
        preset: length.key().to_string(),
        from,
        to,
    }
}

/// Only a day can be kept, not a month.
fn kept_day(view: &View) -> Option<String> {
    let day = view.day.as_deref().and_then(read_day)?;
    Some(day.to_string())
}

/// `visibility`: `me`, `team` or `link`, as the form sends it.
pub fn new_view(
    view: &View,
    name: &str,
    visibility: &str,
    keeps_day: bool,
    clock: &Clock,
) -> NewView {
    NewView {
        name: name.trim().to_string(),
        visibility: match visibility {
            "team" | "link" => visibility.to_string(),
            _ => "private".to_string(),
        },
        source: view.source.key().to_string(),
        preset: view.preset.to_string(),
        filters: kept_filters(view),
        period: kept_period(view.length, clock),
        day: kept_day(view).filter(|_| keeps_day),
    }
}

/// What changes in a view brought up to `view`.
pub fn changes(view: &View, clock: &Clock) -> ViewChanges {
    ViewChanges {
        source: Some(view.source.key().to_string()),
        preset: Some(view.preset.to_string()),
        filters: Some(kept_filters(view)),
        period: Some(kept_period(view.length, clock)),
        day: Some(kept_day(view)),
        ..ViewChanges::default()
    }
}
