//! The card of a character, at the top of the hub: their portrait, what they wear and their
//! gauges. It decides nothing: the numbers are those the fights use, given by the caller.
mod parts;
mod portrait;

use runique::translation::Lang;

use base_writing::format::filled;
use guild_rpg::{chance::js_numbers::rounded_i32, characters::statistics::Statistics};

use crate::drawing::{Canvas, Ink, Side, painted, round_shade, straight_shade};
use parts::{caption, fitted, panel, tile};

/// The name of the attached file.
pub const PICTURE_NAME: &str = "personnage.png";

const WIDTH: f64 = 900.0;
const HEIGHT: f64 = 470.0;

const EDGE: f64 = 20.0;
const LEFT_PANEL: f64 = 300.0;
const LEFT_MIDDLE: f64 = EDGE + LEFT_PANEL / 2.0;
const RIGHT_PANEL: f64 = LEFT_PANEL + 40.0;
/// Where the right panel is written, and how wide it is there.
const RIGHT: f64 = RIGHT_PANEL + 20.0;
const RIGHT_WIDTH: f64 = WIDTH - RIGHT_PANEL - 20.0 - 40.0;

const SLOTS_TOP: f64 = 66.0;
const SLOT_PITCH: f64 = 44.0;
const GAUGE_PITCH: f64 = 42.0;
/// The last gauge stops as far from its panel as the panel does from the card.
const GAUGES_TOP: f64 = HEIGHT - EDGE - parts::GAUGE_HEIGHT - EDGE - GAUGE_PITCH * 2.0;

const TEXT: Ink = Ink::of(0xede9f7);
const FAINT: Ink = Ink::of(0xa79fbf);
const FAINTER: Ink = Ink::of(0x6e6688);
const VIOLET: Ink = Ink::of(0x8b5cf6);
const SOFT_VIOLET: Ink = VIOLET.faded(0.18);

/// A slot of the equipment.
pub struct CardSlot {
    /// What the slot is, already in the language of the player.
    pub label: String,
    /// What is worn there, `None` when it is empty.
    pub item: Option<CardItem>,
    /// The level that opens it, for a player who hasn't reached it.
    pub locked_until: Option<i32>,
}

pub struct CardItem {
    pub name: String,
    /// As the database names it: `RARE`…
    pub rarity: String,
    /// How many times it was forged.
    pub upgrade: i32,
}

pub struct CardGauge {
    pub current: i64,
    pub most: i64,
    /// Both numbers as they are read: `1.2k / 3k`.
    pub shown: String,
}

/// The title a player wears.
pub struct CardTitle {
    pub name: String,
    /// `#RRGGBB`.
    pub color: String,
}

pub struct CharacterCard {
    pub name: String,
    pub avatar_url: Option<String>,
    pub level: i32,
    /// Already in the language of the player.
    pub class_name: Option<String>,
    pub statistics: Statistics,
    pub health: CardGauge,
    pub experience: CardGauge,
    pub energy: CardGauge,
    pub slots: Vec<CardSlot>,
    /// The name of their guild, with its emoji.
    pub guild_name: Option<String>,
    pub title: Option<CardTitle>,
}

/// A text of the card.
fn said(lang: Lang, name: &str) -> String {
    lang.get(&format!("bot.y1_card_{name}")).into_owned()
}

impl CharacterCard {
    /// The card as PNG, `None` when it can't be drawn.
    pub async fn draw(self, lang: Lang) -> Option<Vec<u8>> {
        let avatar = match &self.avatar_url {
            Some(address) => portrait::avatar(address).await,
            None => None,
        };
        painted("carte de personnage", move || {
            let mut canvas = Canvas::new(WIDTH, HEIGHT)?;
            background(&mut canvas);
            self.identity(&mut canvas, lang);
            self.equipment(&mut canvas, lang);
            let avatar = avatar.as_deref().map(|avatar| &avatar[..]);
            portrait::portrait(&mut canvas, avatar, &self.name);
            Some(canvas)
        })
        .await
    }

    /// Who the character is, and their numbers in a fight.
    fn identity(&self, canvas: &mut Canvas, lang: Lang) {
        panel(canvas, EDGE, LEFT_PANEL);
        let mut line = |text: &str, y: f64, size: f64, ink: Ink| {
            let text = fitted(text, size, LEFT_PANEL - 40.0);
            canvas.write_above(&text, (LEFT_MIDDLE, y), size, ink, Side::Center);
        };
        line(&self.name, 280.0, 24.0, TEXT);
        line(&self.rank(lang), 304.0, 14.0, FAINT);
        if let Some(title) = &self.title {
            let ink = Ink::chosen(&title.color).unwrap_or(FAINT);
            line(&title.name, 50.0, 15.0, ink);
        }
        if let Some(guild) = &self.guild_name {
            line(guild, 326.0, 12.0, FAINTER);
        }

        const TILE: f64 = 80.0;
        const PITCH: f64 = TILE + 10.0;
        let numbers = [
            ("attack", self.statistics.attack),
            ("defense", self.statistics.defense),
            ("speed", self.statistics.speed),
        ];
        let mut x = LEFT_MIDDLE - TILE / 2.0 - PITCH;
        for (name, number) in numbers {
            let place = (x, 348.0);
            tile(canvas, place, TILE, &number.to_string(), &said(lang, name));
            x += PITCH;
        }
        let percent = rounded_i32(self.statistics.critical_chance * 100.0).to_string();
        let critical = filled(said(lang, "crit"), "percent", &percent);
        let place = (LEFT_MIDDLE, 428.0);
        canvas.write_above(&critical, place, 12.0, FAINTER, Side::Center);
    }

    /// The class and the level.
    fn rank(&self, lang: Lang) -> String {
        let level = self.level.to_string();
        match &self.class_name {
            // The name last: it could hold what looks like a key.
            Some(class) => {
                let rank = filled(said(lang, "class_level"), "level", &level);
                filled(rank, "className", class)
            }
            None => filled(said(lang, "level"), "level", &level),
        }
    }

    /// What they wear, and their gauges.
    fn equipment(&self, canvas: &mut Canvas, lang: Lang) {
        panel(canvas, RIGHT_PANEL, WIDTH - RIGHT_PANEL - 20.0);
        caption(canvas, &said(lang, "equipment"), 52.0);
        let mut y = SLOTS_TOP;
        for slot in &self.slots {
            slot.draw(canvas, y, lang);
            y += SLOT_PITCH;
        }
        // Without it, the empty space above the gauges would look like a mistake.
        caption(canvas, &said(lang, "progression"), GAUGES_TOP - 32.0);
        let gauges = [
            ("health", &self.health, Ink::of(0xe05263)),
            ("experience", &self.experience, Ink::of(0x4cc9f0)),
            ("energy", &self.energy, Ink::of(0xf4d35e)),
        ];
        let mut y = GAUGES_TOP;
        for (name, gauge, ink) in gauges {
            gauge.draw(canvas, y, &said(lang, name), ink);
            y += GAUGE_PITCH;
        }
    }
}

fn background(canvas: &mut Canvas) {
    let size = (WIDTH, HEIGHT);
    let inks = [(0.0, Ink::of(0x161221)), (1.0, Ink::of(0x1f1930))];
    canvas.rectangle((0.0, 0.0), size, straight_shade((0.0, 0.0), size, &inks));
    // Some light behind the portrait gives the left panel its depth.
    let inks = [(0.0, SOFT_VIOLET), (1.0, Ink::of(0x000000).faded(0.0))];
    let light = round_shade((170.0, 200.0), 20.0, 320.0, &inks);
    canvas.rectangle((0.0, 0.0), size, light);
}
