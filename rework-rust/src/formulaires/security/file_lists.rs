//! The files a filter names: the families the bot knows.
use runique::prelude::*;

use crate::guild::raid_protection::file_rules::GROUPS;

/// The field `name`, a box for each family. Their label is the page's.
pub(super) fn families(name: &str) -> ChoiceField {
    GROUPS
        .iter()
        .fold(ChoiceField::new(name).multiple(), |field, (family, _)| {
            field.add_choice(family, "")
        })
}
