//! What is known of domains: those never refused, and the part of a host that names who
//! holds it (`scamHeuristics.ts`, which writes what the database holds).

/// The addresses of Discord and Steam: never refused, and the ones a scam copies.
pub(super) const OFFICIAL: &[&str] = &[
    "discord.com",
    "discord.gg",
    "discordapp.com",
    "discordapp.net",
    "discord.gift",
    "steamcommunity.com",
    "steampowered.com",
];
/// Never learnt nor blocked, even inside a scam: a bot pastes a video as well as
/// its own site. The address shorteners are among them, half the web uses them.
const HARMLESS: &[&str] = &[
    "google.com",
    "youtube.com",
    "youtu.be",
    "twitter.com",
    "x.com",
    "facebook.com",
    "instagram.com",
    "tiktok.com",
    "twitch.tv",
    "reddit.com",
    "github.com",
    "gitlab.com",
    "wikipedia.org",
    "tenor.com",
    "giphy.com",
    "imgur.com",
    "spotify.com",
    "amazon.com",
    "paypal.com",
    "microsoft.com",
    "apple.com",
    "telegram.org",
    "t.me",
    "whatsapp.com",
    "bit.ly",
    "tinyurl.com",
    "t.co",
    "cutt.ly",
    "is.gd",
    "rb.gy",
    "shorturl.at",
    "goo.gl",
    "linktr.ee",
    "carrd.co",
    "notion.so",
];
/// Those who lend an address to anyone: the whole host names the scam, not the
/// lender.
const LENDERS: &[&str] = &[
    "vercel.app",
    "pages.dev",
    "workers.dev",
    "netlify.app",
    "github.io",
    "web.app",
    "firebaseapp.com",
    "herokuapp.com",
    "blogspot.com",
    "weebly.com",
    "wixsite.com",
    "glitch.me",
    "replit.app",
    "repl.co",
    "ngrok.io",
    "ngrok-free.app",
    "onrender.com",
    "framer.website",
    "webflow.io",
    "my.canva.site",
];
const TWO_PART_ENDINGS: &[&str] = &[
    "co.uk", "org.uk", "com.br", "com.au", "co.jp", "co.in", "com.tr", "com.mx", "co.za",
];

pub(super) fn is_under(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .is_some_and(|before| before.is_empty() || before.ends_with('.'))
}

pub(super) fn is_harmless(host: &str) -> bool {
    let mut known = OFFICIAL.iter().chain(HARMLESS);
    known.any(|domain| is_under(host, domain))
}

/// What a scam is kept under: `go.sedowin.com` is `sedowin.com`, but
/// `promo.vercel.app` stays whole.
pub(super) fn kept_as(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    let last = |count: usize| labels[labels.len().saturating_sub(count)..].join(".");
    let lender = LENDERS
        .iter()
        .find(|lender| host.len() > lender.len() && is_under(host, lender));
    if let Some(lender) = lender {
        return last(lender.split('.').count() + 1);
    }
    if TWO_PART_ENDINGS.contains(&last(2).as_str()) {
        last(3)
    } else {
        last(2)
    }
}

/// `a.b.fr` with what it is under: `a.b.fr`, `b.fr`.
pub(super) fn with_parents(host: &str) -> Vec<&str> {
    let mut parents = Vec::new();
    let mut rest = Some(host);
    while let Some(host) = rest.filter(|host| host.contains('.')) {
        parents.push(host);
        rest = host.split_once('.').map(|(_, parent)| parent);
    }
    parents
}
