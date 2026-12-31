//! Which floor comes at each height: the drawn ones first, one of the variants
//! of each being drawn by its weight, then the tower starts again or generates
//! new ones.
use super::{floor::Floor, generated};
use crate::{chance::js_numbers::rounded_i32, tower::choices::FloorsAfter};

/// Where a drawing stands in the climb.
#[derive(Clone, Debug)]
pub struct Card {
    pub floor: i32,
    /// The letter of a variant, empty for a floor without any.
    pub variant: String,
    /// The chance of being drawn among the variants, as a percentage.
    pub chance: i32,
}

/// The drawings of each floor, by their place: a variant joins the one before.
fn floors_of(drawings: &[Floor]) -> Vec<Vec<usize>> {
    let mut floors: Vec<Vec<usize>> = Vec::new();
    for (place, drawing) in drawings.iter().enumerate() {
        match floors.last_mut() {
            Some(variants) if drawing.is_variant => variants.push(place),
            _ => floors.push(vec![place]),
        }
    }
    floors
}

/// How many floors are drawn, without their variants.
pub fn drawn_floors(drawings: &[Floor]) -> usize {
    floors_of(drawings).len()
}

fn weight_of(drawings: &[Floor], variants: &[usize]) -> i32 {
    variants.iter().map(|place| drawings[*place].weight).sum()
}

/// The place of each drawing, in their order.
pub fn cards(drawings: &[Floor]) -> Vec<Card> {
    let mut cards = Vec::with_capacity(drawings.len());
    for (floor, variants) in (1..).zip(floors_of(drawings)) {
        let total = f64::from(weight_of(drawings, &variants));
        for (letter, place) in ('A'..).zip(&variants) {
            let weight = f64::from(drawings[*place].weight);
            let is_variant = variants.len() > 1;
            cards.push(Card {
                floor,
                variant: if is_variant {
                    letter.to_string()
                } else {
                    String::new()
                },
                chance: rounded_i32(weight / total * 100.0),
            });
        }
    }
    cards
}

/// The drawing of a floor of the climb, by its place. The same climb always
/// finds the same variant.
pub fn played_card(drawings: &[Floor], floor: i32, seed: i32) -> Option<usize> {
    let floors = floors_of(drawings);
    let depth = floor.max(1);
    let height = usize::try_from(depth - 1).ok()?;
    let variants = floors.get(height.checked_rem(floors.len())?)?;
    let [only] = variants.as_slice() else {
        let mixed = (seed ^ 0x27d4_eb2d)
            .wrapping_mul(0x1656_67b1)
            .wrapping_add(depth.wrapping_mul(0x9e37_79b1_u32.cast_signed()))
            .cast_unsigned();
        let total = u32::try_from(weight_of(drawings, variants)).ok()?;
        let mut roll = i64::from(mixed.checked_rem(total)?);
        for place in variants {
            roll -= i64::from(drawings[*place].weight);
            if roll < 0 {
                return Some(*place);
            }
        }
        return variants.last().copied();
    };
    Some(*only)
}

/// The floor at this height. Without any drawing they are all generated.
pub fn floor_at(
    drawings: &[Floor],
    floor: i32,
    after: FloorsAfter,
    seed: i32,
    has_fog: bool,
) -> Floor {
    let drawn = i32::try_from(drawn_floors(drawings)).unwrap_or(i32::MAX);
    let is_drawn = floor <= drawn || after == FloorsAfter::Loop;
    let card = is_drawn.then(|| played_card(drawings, floor, seed));
    match card.flatten() {
        Some(place) => drawings[place].clone(),
        None => generated::generate(generated::floor_seed(seed, floor), has_fog, floor),
    }
}
