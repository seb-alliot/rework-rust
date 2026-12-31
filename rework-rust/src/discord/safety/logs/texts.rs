//! The texts of the journals.
use runique::translation::Lang;

use discord_shared::language::said;

pub fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}
