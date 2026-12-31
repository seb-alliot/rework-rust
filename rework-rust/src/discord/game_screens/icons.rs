//! The icons, the colours and the gauges of the game (`rpgIcons.ts`).
use base_discord::server_content::emojis::Emojis;
use base_writing::format::grouped_number;

/// The colour of a screen, by what it is about.
pub mod colors {
    /// The character, the bag.
    pub const HUB: u32 = 0x8b5cf6;
    /// All that is bought and sold.
    pub const TRADE: u32 = 0xd9a441;
    /// Fights, bosses, raids.
    pub const COMBAT: u32 = 0xd64545;
    /// Guilds, clans, wars.
    pub const TEAM: u32 = 0x3f8ecc;
    /// Recipes, forge, enchantments.
    pub const CRAFT: u32 = 0xa1663a;
    /// Journeys, bestiary.
    pub const WILD: u32 = 0x3fa66a;
}

/// For a name the bot has no emoji under: Discord refuses an empty one.
const LAST_RESORT: &str = "•";
const EMPTY: [&str; 3] = ["barEmptyL", "barEmptyM", "barEmptyR"];
const USUAL_SEGMENTS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gauge {
    Health,
    Energy,
    Xp,
}

impl Gauge {
    /// Its left end, its middle and its right end.
    const fn segments(self) -> [&'static str; 3] {
        match self {
            Self::Health => ["rpgBarHpL", "rpgBarHpM", "rpgBarHpR"],
            Self::Energy => ["rpgBarEnL", "rpgBarEnM", "rpgBarEnR"],
            Self::Xp => ["rpgBarXpL", "rpgBarXpM", "rpgBarXpR"],
        }
    }
}

fn ratio(current: i64, most: i64) -> f64 {
    (current as f64 / Ord::max(1, most) as f64).clamp(0.0, 1.0)
}

pub trait GameIcons {
    /// The emoji the bot knows as `name`.
    fn icon(&self, name: &str) -> String;

    /// Empty for a rarity the game doesn't have.
    fn rarity(&self, rarity: &str) -> String {
        let name = match rarity {
            "COMMON" => "rarCommon",
            "UNCOMMON" => "rarUncommon",
            "RARE" => "rarRare",
            "EPIC" => "rarEpic",
            "LEGENDARY" => "rarLegendary",
            _ => return String::new(),
        };
        self.icon(name)
    }

    /// The icon of a kind of item.
    fn item_kind(&self, kind: &str) -> String {
        self.icon(match kind {
            "WEAPON" => "rpgSword",
            "ARMOR" => "rpgArmor",
            "ACCESSORY" => "rpgAccessory",
            "POTION" => "rpgPotion",
            "QUEST" => "rpgKey",
            "MATERIAL" => "rpgCraft",
            "SCROLL" => "rpgEnchant",
            _ => "rpgBag",
        })
    }

    /// `size` segments, as many lit as are wholly reached: a gauge never looks full
    /// before it is.
    fn segments(&self, current: i64, most: i64, gauge: Gauge, size: usize) -> String {
        let lit = (ratio(current, most) * size as f64).floor() as usize;
        (0..size)
            .map(|at| {
                let place = match at {
                    0 => 0,
                    _ if at + 1 == size => 2,
                    _ => 1,
                };
                let names = if at < lit { gauge.segments() } else { EMPTY };
                self.icon(names[place])
            })
            .collect()
    }

    /// A gauge and its percentage.
    fn gauge(&self, current: i64, most: i64, gauge: Gauge) -> String {
        let percentage = (ratio(current, most) * 100.0).round();
        let segments = self.segments(current, most, gauge, USUAL_SEGMENTS);
        format!("{segments} ({percentage}%)")
    }

    /// A gauge, its percentage and its figures.
    fn counted_gauge(&self, current: i64, most: i64, gauge: Gauge) -> String {
        format!("{} {current}/{most}", self.gauge(current, most, gauge))
    }

    /// The health of a fighter, in figures: what matters is how much is left.
    fn health_in_fight(&self, current: i64, most: i64) -> String {
        let current = Ord::max(0, current);
        let segments = self.segments(current, most, Gauge::Health, USUAL_SEGMENTS);
        format!("{segments} `{current}/{most} PV`")
    }
}

impl GameIcons for Emojis {
    fn icon(&self, name: &str) -> String {
        let asked = format!(":{name}:");
        let drawn = self.draw(&asked);
        if drawn == asked {
            LAST_RESORT.to_string()
        } else {
            drawn
        }
    }
}

/// The figure of a gauge, readable however big it is: `99 999`, `123 k`, `1,2 M`.
pub fn gauge_number(number: i64) -> String {
    match number.abs() {
        0..100_000 => grouped(number),
        100_000..1_000_000 => format!("{} k", number.div_euclid(1_000)),
        1_000_000..10_000_000 => {
            let tenths = number.div_euclid(100_000);
            let sign = if tenths < 0 { "-" } else { "" };
            let (whole, rest) = (tenths.abs() / 10, tenths.abs() % 10);
            if rest == 0 {
                format!("{sign}{whole} M")
            } else {
                format!("{sign}{whole},{rest} M")
            }
        }
        _ => format!("{} M", grouped_number(number.div_euclid(1_000_000), "fr")),
    }
}

fn grouped(number: i64) -> String {
    grouped_number(number, "fr").replace('\u{202f}', " ")
}
