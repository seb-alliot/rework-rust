//! The actions that weigh on a server: bans, accesses, security turned off. The
//! journal is free text: it is compared without its capitals nor its accents, as
//! `packages/shared/src/logs/sensitive.ts` does.
use std::cell::LazyCell;

use base_writing::format::without_accents;

const SECURITY: [&str; 8] = [
    "securit",
    "raid",
    "spam",
    "shield",
    "vision",
    "captcha",
    "automod",
    "verification",
];
const TURNED_OFF: [&str; 5] = ["desactiv", "coup", "arret", "disable", "off"];
/// Enough on their own, wherever they are.
const PHRASES: [&str; 17] = [
    "mode raid desactive",
    "creation cle api",
    "suppression cle api",
    "suppression en masse",
    "suppression groupee",
    "suppression en cascade",
    "purge en cascade",
    "purge massive",
    "purge des messages",
    "bulkdelete",
    "bulk delete",
    "nettoyage des bans",
    "suppression salon",
    "suppression du salon",
    "suppression role",
    "suppression du role",
    "deban",
];
/// The same as whole words.
const WORDS: [&str; 10] = [
    "ban",
    "bannissement",
    "bannir",
    "softban",
    "kick",
    "expulser",
    "promotion",
    "retrogradation",
    "promote",
    "demote",
];
/// The same, one after the other.
const IN_ORDER: [&[&str]; 9] = [
    &["modification ", "permission ", "role"],
    &["modification ", "permissions ", "role"],
    &["mise a jour ", "permission ", "role"],
    &["mise a jour ", "permissions ", "role"],
    &["permission", "role", "modifi"],
    &["permission", "role", "mis"],
    &["creation ", "cle api"],
    &["creation ", "cle mcp"],
    &["api", "key", "create"],
];

pub fn is_sensitive(action: &str, module: &str) -> bool {
    let action = without_accents(action);
    let says = |texts: &[&str]| texts.iter().any(|text| action.contains(text));
    // Few actions need their module read.
    let module = LazyCell::new(|| without_accents(module));
    let is_about = |texts: &[&str]| texts.iter().any(|text| module.contains(text));
    let mut words = action.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_');
    // `channel.delete`, `channel_delete`: the codes of the bot.
    let has_code = |code: &str| {
        let kept = action.replace([' ', '_', '.', '-'], "");
        kept.contains(code)
    };

    says(&PHRASES)
        || words.any(|word| {
            WORDS.contains(&word) || word.starts_with("unban") || word.starts_with("expuls")
        })
        || has_code("channeldelete")
        || IN_ORDER.iter().any(|texts| follow(&action, texts))
        || (says(&TURNED_OFF) && is_about(&SECURITY))
        || (says(&["permission", "acces role"])
            && is_about(&["role", "staff", "securit", "serveur"]))
        || (says(&["acces admin", "acces dashboard", "administrateur"])
            && is_about(&["acces", "role", "staff"]))
}

fn follow(text: &str, parts: &[&str]) -> bool {
    let mut rest = Some(text);
    for part in parts {
        rest = rest
            .and_then(|rest| rest.split_once(part))
            .map(|(_, after)| after);
    }
    rest.is_some()
}
