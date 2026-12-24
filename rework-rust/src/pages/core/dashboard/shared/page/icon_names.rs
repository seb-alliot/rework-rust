//! The icons the bot names as its Svelte dashboard does, such as `LayoutGrid`.

/// Those `static/icons.svg` has under another name.
const RENAMED: [(&str, &str); 3] = [
    ("ArrowDownBox", "package-open"),
    ("Card", "ticket"),
    ("Paper", "file-text"),
];
const SYMBOLS: &str = include_str!("../../../../../../static/icons.svg");

/// `LayoutGrid` as `layout-grid`.
pub fn icon_of(name: &str) -> String {
    if let Some((_, icon)) = RENAMED.iter().find(|(registry, _)| *registry == name) {
        return (*icon).to_owned();
    }
    let mut icon = String::new();
    let mut previous = '-';
    for letter in name.chars() {
        let starts_word = letter.is_uppercase() || letter.is_numeric();
        if starts_word && previous != '-' {
            icon.push('-');
        }
        icon.extend(letter.to_lowercase());
        previous = letter;
    }
    icon
}

/// The same for a name written by hand: `None` when there is no such icon.
pub fn known_icon(name: &str) -> Option<String> {
    let icon = icon_of(name);
    SYMBOLS.contains(&format!("id=\"{icon}\"")).then_some(icon)
}

/// The icon of a family of notifications.
pub fn category_icon(category: &str) -> &'static str {
    match category {
        "staff" => "user-check",
        "planning" => "calendar",
        "recruitment" => "users",
        "moderation" => "shield",
        "security" => "lock",
        "tickets" => "ticket",
        "community" => "sparkles",
        _ => "cpu",
    }
}
