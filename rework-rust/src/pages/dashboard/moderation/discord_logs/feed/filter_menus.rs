//! What narrows the list: the shortcuts, the menus, and the chips of what is on.
use runique::prelude::*;

use super::{
    address::{Address, Source, View},
    counting::by_count,
    entries::LogEntry,
    presets,
    server_names::ServerNames,
};
use base_writing::journal_texts::translated;
use tools::writing::translated_texts::{number, text, text_with};

/// As `logs_filters` of `components/logs/filters.html` takes them.
#[derive(Serialize)]
pub struct FilterMenus {
    count: usize,
    see_results: String,
    menus: Vec<Menu>,
    presets: Vec<Preset>,
}

#[derive(Serialize)]
struct Menu {
    id: &'static str,
    label: String,
    tip: String,
    picked: usize,
    options: Vec<MenuOption>,
}

#[derive(Serialize)]
struct MenuOption {
    label: String,
    count: i64,
    address: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Preset {
    label: String,
    address: String,
    is_on: bool,
}

#[derive(Serialize)]
pub struct Chip {
    pub label: String,
    remove: String,
    address: String,
    /// Only shown on a phone, where the shortcuts are in a sheet.
    pub is_preset: bool,
}

#[derive(Clone, Copy)]
enum Filter {
    Who,
    Module,
    Channel,
}

impl Filter {
    fn picked(self, view: &View) -> &[String] {
        match self {
            Self::Who => &view.who,
            Self::Module => &view.modules,
            Self::Channel => &view.channels,
        }
    }

    fn picked_mut(self, view: &mut View) -> &mut Vec<String> {
        match self {
            Self::Who => &mut view.who,
            Self::Module => &mut view.modules,
            Self::Channel => &mut view.channels,
        }
    }

    /// The page once `value` is turned on or off.
    fn turned(self, address: &Address, guild_id: &str, value: &str) -> String {
        address.with(guild_id, |address| {
            let picked = self.picked_mut(&mut address.view);
            let count = picked.len();
            picked.retain(|other| other != value);
            if picked.len() == count {
                picked.push(value.to_string());
            }
        })
    }

    fn name_of(self, value: &str, names: &ServerNames) -> String {
        match self {
            Self::Channel => names.channel(Some(value)).unwrap_or_default(),
            Self::Who => value.to_string(),
            Self::Module => translated(value),
        }
    }

    fn menu(self, address: &Address, entries: &[LogEntry], names: &ServerNames) -> Menu {
        let view = &address.view;
        let (id, label, tip) = match self {
            Self::Who => ("who", "lgj_filter_who", "lgj_filter_who_tip"),
            Self::Module if view.source == Source::Automod => {
                ("module", "dam_col_rule", "lgj_filter_module_tip")
            }
            Self::Module => ("module", "lgj_filter_module", "lgj_filter_module_tip"),
            Self::Channel => ("channel", "lgj_filter_channel", "lgj_filter_channel_tip"),
        };
        let mut counts = by_count(entries.iter().filter_map(|entry| match self {
            Self::Who => Some(entry.actor.name.as_str()),
            Self::Module => Some(entry.module.as_str()),
            Self::Channel => entry.channel_id.as_deref(),
        }));
        let picked = self.picked(view);
        for value in picked {
            if !counts.iter().any(|(known, _)| known == value) {
                counts.push((value.clone(), 0));
            }
        }
        Menu {
            id,
            label: text(label),
            tip: text(tip),
            picked: picked.len(),
            options: counts
                .into_iter()
                .map(|(value, count)| MenuOption {
                    label: self.name_of(&value, names),
                    count,
                    address: self.turned(address, &names.names.guild_id, &value),
                    is_on: picked.contains(&value),
                })
                .collect(),
        }
    }
}

impl FilterMenus {
    /// `entries`: those the choices are counted on. `total`: how many there are.
    pub fn of(address: &Address, entries: &[LogEntry], total: i64, names: &ServerNames) -> Self {
        let source = address.view.source;
        let guild_id = &names.names.guild_id;
        // What the staff does has no channel.
        let filters = [Filter::Who, Filter::Module, Filter::Channel]
            .into_iter()
            .take(if source == Source::Staff { 2 } else { 3 });
        Self {
            count: address.view.filter_count(),
            see_results: text_with("lgj_see_results", &[("n", &number(total))]),
            menus: filters
                .map(|filter| filter.menu(address, entries, names))
                .collect(),
            presets: presets::of(source)
                .iter()
                .map(|(id, label)| Preset {
                    label: text(label),
                    address: address.with(guild_id, |address| address.view.preset = id),
                    is_on: address.view.preset == *id,
                })
                .collect(),
        }
    }
}

/// One for each filter that is on.
pub fn chips(address: &Address, names: &ServerNames) -> Vec<Chip> {
    let guild_id = &names.names.guild_id;
    let view = &address.view;
    let chip = |label: String, address: String, is_preset| Chip {
        remove: text_with("lgj_chip_remove", &[("label", &label)]),
        label,
        address,
        is_preset,
    };
    let mut chips = Vec::new();
    if view.preset != presets::ALL {
        let address = address.with(guild_id, |address| address.view.preset = presets::ALL);
        chips.push(chip(
            text(presets::label_of(view.source, view.preset)),
            address,
            true,
        ));
    }
    for (filter, label) in [
        (Filter::Who, "lgj_chip_who"),
        (Filter::Module, "lgj_chip_module"),
        (Filter::Channel, "lgj_chip_channel"),
    ] {
        for value in filter.picked(view) {
            let name = filter.name_of(value, names);
            chips.push(chip(
                text_with(label, &[("value", &name)]),
                filter.turned(address, guild_id, value),
                false,
            ));
        }
    }
    if !view.search.is_empty() {
        let address = address.with(guild_id, |address| address.view.search.clear());
        chips.push(chip(format!("« {} »", view.search), address, false));
    }
    chips
}
