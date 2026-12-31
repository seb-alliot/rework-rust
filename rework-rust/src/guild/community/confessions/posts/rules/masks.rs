//! The names worn by who replies: always the same through a confession, and never told to
//! be whose.
use std::collections::HashSet;

use runique::translation::Lang;

use base_security::crypto::random_bytes;

/// In French, then in English.
type Name = (&'static str, &'static str);

const ANIMALS: [Name; 20] = [
    ("Renard", "Fox"),
    ("Hibou", "Owl"),
    ("Loutre", "Otter"),
    ("Panda", "Panda"),
    ("Koala", "Koala"),
    ("Tortue", "Turtle"),
    ("Lynx", "Lynx"),
    ("Dauphin", "Dolphin"),
    ("Hérisson", "Hedgehog"),
    ("Moineau", "Sparrow"),
    ("Castor", "Beaver"),
    ("Lapin", "Rabbit"),
    ("Tigre", "Tiger"),
    ("Baleine", "Whale"),
    ("Cygne", "Swan"),
    ("Loup", "Wolf"),
    ("Chouette", "Barn Owl"),
    ("Phoque", "Seal"),
    ("Girafe", "Giraffe"),
    ("Papillon", "Butterfly"),
];

const COLORS: [Name; 10] = [
    ("turquoise", "Turquoise"),
    ("indigo", "Indigo"),
    ("orange", "Orange"),
    ("corail", "Coral"),
    ("émeraude", "Emerald"),
    ("ivoire", "Ivory"),
    ("lavande", "Lavender"),
    ("olive", "Olive"),
    ("saumon", "Salmon"),
    ("cannelle", "Cinnamon"),
];

const COUNT: usize = ANIMALS.len() * COLORS.len();

/// A mask nobody wears yet, drawn at random: an order would tell who came first. Once all
/// are worn, they start again with a number.
pub(in crate::posts) fn drawn(worn: &HashSet<i32>) -> i32 {
    let free: Vec<i32> = (0..COUNT as i32)
        .filter(|mask| !worn.contains(mask))
        .collect();
    if free.is_empty() {
        return worn.iter().max().map_or(0, |last| last + 1);
    }
    let drawn = u64::from_le_bytes(random_bytes().unwrap_or_default());
    free[(drawn % free.len() as u64) as usize]
}

pub(in crate::posts) fn name(mask: i32, lang: Lang) -> String {
    let mask = usize::try_from(mask).unwrap_or_default();
    let (place, round) = (mask % COUNT, mask / COUNT);
    let animal = ANIMALS[place % ANIMALS.len()];
    let color = COLORS[place / ANIMALS.len()];
    let name = if lang == Lang::Fr {
        format!("{} {}", animal.0, color.0)
    } else {
        format!("{} {}", color.1, animal.1)
    };
    match round {
        0 => name,
        round => format!("{name} {}", round + 1),
    }
}
