//! The permissions that harm in the wrong hands, as the cards write them.
use runique::translation::Lang;

use base_discord::rights::permissions::names;
use discord_shared::language::said;
use guild_raid_protection::security_audit::DANGEROUS;

/// Those among `permissions`, in bold when they may destroy the server; `None` when there
/// is none.
pub fn dangerous_among(lang: Lang, permissions: u128) -> Option<String> {
    let found = DANGEROUS
        .iter()
        .filter(|(flag, ..)| permissions & flag != 0);
    let found: Vec<String> = found
        .map(|(_, text, is_critical)| {
            let name = said(lang, &format!("y1_audit_{text}"));
            if *is_critical {
                format!("**{name}**")
            } else {
                name
            }
        })
        .collect();
    (!found.is_empty()).then(|| found.join(", "))
}

pub fn is_critical(permissions: u128) -> bool {
    let mut critical = DANGEROUS.iter().filter(|(.., is_critical)| *is_critical);
    critical.any(|(flag, ..)| permissions & flag != 0)
}

/// All of `permissions`: the dangerous ones first, the others under their name on Discord.
pub fn listed(lang: Lang, permissions: u128) -> String {
    let dangerous = DANGEROUS.iter().fold(0, |all, (flag, ..)| all | flag);
    let others = names(permissions & !dangerous);
    let others = others.into_iter().map(|name| format!("`{name}`"));
    let all = dangerous_among(lang, permissions).into_iter().chain(others);
    Vec::from_iter(all).join(", ")
}
