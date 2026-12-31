//! Lists too long for where they are shown.
use base_writing::sent_values::length;

/// The items that fit in `longest` characters, then how many are left (`joinWithin` of
/// `apps/bot/src/commands/utility/info.ts`).
pub fn joined_within(
    items: &[impl AsRef<str>],
    separator: &str,
    longest: usize,
    more: impl Fn(usize) -> String,
) -> String {
    let mut joined = String::new();
    for (place, item) in items.iter().enumerate() {
        let (item, between) = (item.as_ref(), if place == 0 { "" } else { separator });
        let left = items.len() - place - 1;
        // The room for the number of the others, when some are left.
        let room = if left == 0 {
            0
        } else {
            length(&more(left)) + length(separator)
        };
        if length(&joined) + length(between) + length(item) + room > longest {
            return joined + between + &more(left + 1);
        }
        joined.push_str(between);
        joined.push_str(item);
    }
    joined
}
