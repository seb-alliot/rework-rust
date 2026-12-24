//! The blocks of the home page: those there are, who may see them, and how the
//! member laid them out (`bentoLayout` of `guild::preferences`).
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use pages_core::dashboard::layout::page_frame::Overview;

/// The columns and the rows a block takes at most.
const LARGEST_SPAN: u8 = 3;

/// Who may see a block.
enum Readers {
    Anyone,
    /// Who manages the settings.
    Managers,
    /// Who may view this section.
    Section(&'static str),
}

pub struct Module {
    pub id: &'static str,
    pub icon: &'static str,
    readers: Readers,
}

const fn module(id: &'static str, icon: &'static str, readers: Readers) -> Module {
    Module { id, icon, readers }
}

/// In the order of the library.
pub const MODULES: [Module; 30] = [
    module("liveStats", "users", Readers::Section("analytics")),
    module("analytics", "trending-up", Readers::Section("analytics")),
    module("system", "cpu", Readers::Anyone),
    module("channels", "hash", Readers::Section("analytics")),
    module("moderation", "shield", Readers::Section("sanctions")),
    module("members", "award", Readers::Section("members")),
    module("notifications", "inbox", Readers::Section("inbox")),
    module("staff", "users", Readers::Section("staff_directory")),
    module("audit", "activity", Readers::Section("logs")),
    module("botLanguage", "globe", Readers::Managers),
    module("timezone", "clock", Readers::Managers),
    module("actions", "plus-circle", Readers::Anyone),
    module("notes", "edit-3", Readers::Anyone),
    module("serverInfo", "server", Readers::Anyone),
    module("botHosting", "cpu", Readers::Anyone),
    module("news", "book", Readers::Section("news")),
    module("quickGuide", "info", Readers::Anyone),
    module("clockWeather", "clock", Readers::Anyone),
    module("economy", "dollar-sign", Readers::Section("economy")),
    module("leveling", "bar-chart-2", Readers::Section("leveling")),
    module("tickets", "message-square", Readers::Section("tickets")),
    module("invites", "user-plus", Readers::Section("members")),
    module("events", "calendar", Readers::Section("events")),
    module("polls", "bar-chart", Readers::Section("polls")),
    module("staffServer", "shield", Readers::Section("staff_server")),
    module("pulse", "activity", Readers::Section("analytics")),
    module("shield", "shield", Readers::Section("raid_protection")),
    module("myTasks", "check-circle", Readers::Section("doing_lists")),
    module("boosts", "star", Readers::Section("members")),
    module("climate", "bar-chart-2", Readers::Section("analytics")),
];

/// A layout ready to use: its blocks, each with the columns it takes.
pub struct Template {
    pub id: &'static str,
    pub icon: &'static str,
    blocks: &'static [(&'static str, u8)],
}

/// The first one is what a member starts with.
pub const TEMPLATES: [Template; 3] = [
    Template {
        id: "essential",
        icon: "sparkles",
        blocks: &[("liveStats", 3), ("pulse", 1), ("analytics", 2)],
    },
    Template {
        id: "moderation",
        icon: "shield",
        blocks: &[
            ("liveStats", 3),
            ("shield", 1),
            ("tickets", 1),
            ("myTasks", 1),
            ("moderation", 2),
            ("staff", 1),
        ],
    },
    Template {
        id: "community",
        icon: "users",
        blocks: &[
            ("pulse", 1),
            ("climate", 2),
            ("events", 1),
            ("polls", 1),
            ("leveling", 1),
            ("economy", 2),
            ("boosts", 1),
        ],
    },
];

/// A block of a layout, as it is saved.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: &'static str,
    pub col_span: u8,
    pub row_span: u8,
    pub visible: bool,
}

impl Module {
    pub fn is_open_to(&self, manages: bool, state: &Overview) -> bool {
        match self.readers {
            Readers::Anyone => true,
            Readers::Managers => manages,
            // Closed only when the server says so.
            Readers::Section(section) => {
                manages
                    || state
                        .feature_access
                        .get(section)
                        .is_none_or(|rights| rights.can_view)
            }
        }
    }

    /// `home_mod_{…}_title`, or `_desc`.
    pub fn text_name(&self, part: &str) -> String {
        format!("home_mod_{}_{part}", self.id.to_lowercase())
    }
}

pub fn module_of(id: &str) -> Option<&'static Module> {
    MODULES.iter().find(|module| module.id == id)
}

impl Template {
    pub fn items(&self) -> Vec<Item> {
        self.blocks
            .iter()
            .map(|&(id, col_span)| Item {
                id,
                col_span,
                row_span: 1,
                visible: true,
            })
            .collect()
    }
}

/// The layout the member saved, or the usual one: every block is in it, those
/// it doesn't know hidden at the end.
pub fn complete(saved: Option<&Value>) -> Vec<Item> {
    let mut items = saved
        .and_then(Value::as_array)
        .map_or_else(|| TEMPLATES[0].items(), |saved| read(saved));
    for module in &MODULES {
        if items.iter().all(|item| item.id != module.id) {
            items.push(Item {
                id: module.id,
                col_span: 1,
                row_span: 1,
                visible: false,
            });
        }
    }
    items
}

/// Without the blocks that don't exist, nor those written twice.
fn read(saved: &[Value]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for item in saved {
        let Some(module) = item["id"].as_str().and_then(module_of) else {
            continue;
        };
        if items.iter().any(|kept| kept.id == module.id) {
            continue;
        }
        items.push(Item {
            id: module.id,
            col_span: span(item["colSpan"].as_u64()),
            row_span: span(item["rowSpan"].as_u64()),
            visible: item["visible"].as_bool().unwrap_or_default(),
        });
    }
    items
}

/// `channels-1-2,pulse-1-1`: blocks asked for with the columns and the rows they
/// take, by a page laying itself out.
pub fn read_block_list(written: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for block in written.split(',') {
        let mut parts = block.split('-');
        let Some(module) = parts.next().and_then(module_of) else {
            continue;
        };
        if items.iter().any(|kept| kept.id == module.id) {
            continue;
        }
        let mut next_span = || span(parts.next().and_then(|span| span.parse().ok()));
        items.push(Item {
            id: module.id,
            col_span: next_span(),
            row_span: next_span(),
            visible: true,
        });
    }
    items
}

fn span(written: Option<u64>) -> u8 {
    let largest = u64::from(LARGEST_SPAN);
    written.map_or(1, |span| span.clamp(1, largest) as u8)
}
