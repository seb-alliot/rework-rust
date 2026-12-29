//! What each site linked is about (`DOMAIN_FAMILIES` of the bot).

const FAMILIES: [(&str, &[&str]); 13] = [
    (
        "video",
        &[
            "youtube.com",
            "tiktok.com",
            "dailymotion.com",
            "vimeo.com",
            "streamable.com",
            "medal.tv",
        ],
    ),
    ("stream", &["twitch.tv", "kick.com"]),
    (
        "social",
        &[
            "x.com",
            "reddit.com",
            "instagram.com",
            "facebook.com",
            "bsky.app",
            "threads.net",
            "linkedin.com",
            "tumblr.com",
        ],
    ),
    ("discord_invite", &["discord.gg"]),
    ("discord", &["discord.com"]),
    (
        "code",
        &["github.com", "gitlab.com", "stackoverflow.com", "npmjs.com"],
    ),
    (
        "game",
        &[
            "steampowered.com",
            "epicgames.com",
            "roblox.com",
            "minecraft.net",
            "itch.io",
            "riotgames.com",
            "op.gg",
        ],
    ),
    ("music", &["spotify.com", "deezer.com", "soundcloud.com"]),
    ("tech", &["apple.com"]),
    ("tool", &["google.com"]),
    ("reference", &["wikipedia.org"]),
    ("image", &["imgur.com", "pinterest.com"]),
    ("shop", &["amazon.fr", "amazon.com", "aliexpress.com"]),
];

pub(super) fn family_of(site: &str) -> &'static str {
    FAMILIES
        .iter()
        .find(|(_, sites)| sites.contains(&site))
        .map_or("other", |(family, _)| family)
}
