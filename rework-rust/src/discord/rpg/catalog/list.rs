//! The items, a page at a time, by type and by where they come from.
use super::{CATALOG, FILTER_KIND, FILTER_SOURCE, OPEN, texts::CatalogTexts};
use crate::bag_screens::{
    bag::{ALL, BagScreen, CATEGORIES},
    item_texts::ItemTexts,
    pages::Paged,
};
use base_discord::requests::messages::{
    components::{Accessory, Button, Component, Style, Text},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use guild_adventures::catalog::{Catalog, Entry, Source};
use guild_progression::{players::Playing, refusals::Stopped};

/// Each comes with its description: more of them wouldn't fit in a message.
const ON_A_PAGE: usize = 5;
const LONGEST_ENTRY: usize = 900;
const LONGEST_DESCRIPTION: usize = 180;
/// The creatures named for each source.
const MOST_NAMES: usize = 3;

/// A place in the catalog, which the buttons of a sheet carry to come back to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogScreen {
    kind: &'static str,
    source: Source,
    page: i32,
}

/// The first page of all of it.
impl Default for CatalogScreen {
    fn default() -> Self {
        Self::at(None, None, 0)
    }
}

impl CatalogScreen {
    /// The place a button names: a filter nobody knows lets everything through.
    pub fn at(kind: Option<&str>, source: Option<&str>, page: i32) -> Self {
        let kind = CATEGORIES.into_iter().find(|known| Some(*known) == kind);
        let mut sources = Source::EACH.into_iter();
        let source = sources.find(|known| Some(known.key()) == source);
        Self {
            kind: kind.unwrap_or(ALL),
            source: source.unwrap_or_default(),
            page: Ord::max(0, page),
        }
    }

    /// The button that leads back here.
    pub(super) fn id(self, seat: &Seat<'_>) -> String {
        let page = self.page.to_string();
        Rpg::id(seat, "nav", &[CATALOG, self.kind, self.source.key(), &page])
    }

    fn shows(self, entry: &Entry) -> bool {
        (self.kind == ALL || entry.item.kind == self.kind) && self.source.gives(entry)
    }

    fn filter_rows(self, seat: &Seat<'_>) -> [Component; 2] {
        let kinds = CATEGORIES.into_iter().map(|kind| Choice {
            label: BagScreen::category_label(seat, kind),
            value: kind.to_string(),
            is_chosen: kind == self.kind,
            ..Choice::default()
        });
        let sources = Source::EACH.into_iter().map(|source| Choice {
            label: seat.source_label(source),
            value: source.key().to_string(),
            is_chosen: source == self.source,
            ..Choice::default()
        });
        // Each menu carries the other filter, which it keeps.
        let by_kind = Asked::one(
            Rpg::id(seat, FILTER_KIND, &[self.source.key()]),
            seat.said("rpg_inventory_category_placeholder"),
        );
        let by_source = Asked::one(
            Rpg::id(seat, FILTER_SOURCE, &[self.kind]),
            seat.said("rpg_itembook_source_placeholder"),
        );
        [
            Component::menu(Menu::of_choices(by_kind, kinds.collect())),
            Component::menu(Menu::of_choices(by_source, sources.collect())),
        ]
    }

    pub(super) fn laid_out(self, seat: &Seat<'_>, catalog: &Catalog) -> View {
        let entries = catalog.entries.iter().filter(|entry| self.shows(entry));
        let entries: Vec<&Entry> = entries.collect();
        let page = entries.page(self.page, ON_A_PAGE);
        let here = Self {
            page: page.number,
            ..self
        };

        let count = catalog.entries.len().to_string();
        let mut parts = vec![
            Component::text(format!(
                "## {} {}\n{}",
                seat.emojis.icon("rpgBag"),
                seat.said("rpg_itembook_title"),
                seat.said_with("rpg_itembook_desc", &[("count", &count)]),
            )),
            Component::separator(true),
            Component::text(format!(
                "### {} · {} ({})",
                BagScreen::category_label(seat, self.kind),
                seat.source_label(self.source),
                entries.len(),
            )),
        ];
        if entries.is_empty() {
            let empty = seat.said("rpg_itembook_empty");
            parts.push(Component::text(format!("*{empty}*")));
        }
        for entry in page.shown {
            let page = here.page.to_string();
            let rest = [
                entry.item.id.as_str(),
                here.kind,
                here.source.key(),
                page.as_str(),
            ];
            let label = seat.said("rpg_itembook_details_btn");
            let open = Button::new(Style::Secondary, Rpg::id(seat, OPEN, &rest), label);
            parts.push(Component::section(
                vec![Text::new(written(seat, entry).shortened(LONGEST_ENTRY))],
                Accessory::Button(open.with_emoji("🔍")),
            ));
        }
        let pages = Rpg::pages_row(seat, page.number, page.count, |page| {
            Self { page, ..here }.id(seat)
        });
        View::of_parts(colors::HUB, parts)
            .with_rows(here.filter_rows(seat))
            .with_rows([pages])
    }
}

impl Screen for CatalogScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let catalog = Catalog::of(seat).await?;
        Ok(self.laid_out(seat, &catalog))
    }
}

fn written(seat: &Seat<'_>, entry: &Entry) -> String {
    let item = &entry.item;
    let mut lines = vec![
        format!("{} **{}**", item.emoji, item.name),
        format!("-# {}", seat.kind_and_level(item)),
    ];
    if !item.description.is_empty() {
        let description = item.description.shortened(LONGEST_DESCRIPTION);
        lines.push(format!("*{description}*"));
    }
    let numbers = seat.numbers_of(item);
    if !numbers.is_empty() {
        lines.push(numbers);
    }
    lines.push(format!("-# {}", origins(seat, entry)));
    lines.join("\n")
}

/// Where to get it, on one line.
fn origins(seat: &Seat<'_>, entry: &Entry) -> String {
    let icon = |name: &str| seat.emojis.icon(name);
    let mut origins: Vec<String> = seat.mark_of(entry).into_iter().collect();
    if entry.is_sold {
        let shop = seat.source_label(Source::Shop);
        let (price, emoji) = (entry.item.price, &seat.settings().currency_emoji);
        origins.push(format!("{} {shop} ({price} {emoji})", icon("rpgShop")));
    }
    if !entry.creatures.is_empty() {
        origins.push(format!("{} {}", icon("rpgFight"), a_few(&entry.creatures)));
    }
    if !entry.bosses.is_empty() {
        origins.push(format!("{} {}", icon("rpgBoss"), a_few(&entry.bosses)));
    }
    if entry.is_crafted {
        let craft = seat.source_label(Source::Craft);
        origins.push(format!("{} {craft}", icon("rpgCraft")));
    }
    origins.extend(seat.victories(entry, a_few));
    if entry.is_in_campaign {
        let campaign = seat.said("rpg_itembook_campaign");
        origins.push(format!("{} {campaign}", icon("rpgKey")));
    }
    origins.join("  ·  ")
}

/// The first names, then how many others.
fn a_few(names: &[String]) -> String {
    let shown = &names[..Ord::min(MOST_NAMES, names.len())];
    let listed = shown.join(", ");
    match names.len() - shown.len() {
        0 => listed,
        others => format!("{listed} +{others}"),
    }
}
