//! A list in the field of an embed (`joinFieldEntries` of `apps/bot/src/utils/embeds.ts`).
use crate::texts::GameText;
use base_writing::sent_values::length;

/// Longer than this, Discord refuses the whole message.
pub const LONGEST_FIELD: usize = 1_024;

pub trait FittedList {
    /// The entries in `longest` characters, never cut in the middle: `more` tells how many
    /// were left out.
    fn fitted(&self, between: &str, longest: usize, more: impl Fn(usize) -> String) -> String;
}

impl FittedList for [String] {
    fn fitted(&self, between: &str, longest: usize, more: impl Fn(usize) -> String) -> String {
        let whole = self.join(between);
        if length(&whole) <= longest {
            return whole;
        }
        let gap = length(between);
        let (mut kept, mut used) = (0, 0);
        for entry in self {
            let added = if kept == 0 { 0 } else { gap } + length(entry);
            let left_out = gap + length(&more(self.len() - kept - 1));
            if used + added + left_out > longest {
                break;
            }
            kept += 1;
            used += added;
        }
        // A single entry already too long: it can only be cut.
        if kept == 0 {
            return self.first().map_or("", String::as_str).shortened(longest);
        }
        let shown = self[..kept].join(between);
        format!("{shown}{between}{}", more(self.len() - kept))
    }
}
