//! The avatars the pages may show, and the initial drawn for who has none, as
//! `discordMedia.ts`.

/// The page's policy refuses the images of anyone else.
pub const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";
/// The avatar Discord gives to who has none: the same for everyone.
const NO_AVATAR: &str = "/embed/avatars/";
/// Behind the initial of who has no avatar, picked by their id.
const COLORS: [&str; 10] = [
    "#7c3aed", "#2563eb", "#0891b2", "#059669", "#ca8a04", "#ea580c", "#dc2626", "#db2777",
    "#4f46e5", "#475569",
];

/// `url`, if it is a picture of Discord's the member picked.
pub fn own_avatar(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES) && !url.contains(NO_AVATAR))
        .map(str::to_string)
}

pub fn initial_of(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map_or_else(|| "?".to_string(), |letter| letter.to_uppercase().collect())
}

/// The same color as the Svelte dashboard draws for that id.
pub fn color_of(seed: &str) -> &'static str {
    let hash = seed.encode_utf16().fold(0x811c_9dc5_u32, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
    });
    COLORS[hash as usize % COLORS.len()]
}
