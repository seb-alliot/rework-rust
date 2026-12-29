//! The addresses written in a text, those a scam hides included, and the domain
//! each is kept under (`scamHeuristics.ts`, which writes what the database
//! holds).
use reqwest::Url;
use unicode_normalization::UnicodeNormalization;

/// Never learnt nor blocked, even inside a scam: a bot pastes a video as well as
/// its own site. The address shorteners are among them, half the web uses them.
const HARMLESS: &[&str] = &[
    "discord.com",
    "discord.gg",
    "discordapp.com",
    "discordapp.net",
    "discord.gift",
    "steamcommunity.com",
    "steampowered.com",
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
/// The endings that make a domain of words written without `https://`. A closed
/// list: `file.js` and `Mr.Beast` are none.
const ENDINGS: &[&str] = &[
    "com", "net", "org", "io", "xyz", "top", "site", "online", "club", "vip", "win", "bet",
    "casino", "gg", "app", "dev", "co", "info", "biz", "live", "fun", "cc", "me", "tv", "ru",
    "gift", "cash", "money", "games", "game", "pro", "shop", "store", "link", "click", "cloud",
    "icu", "cfd", "sbs", "life", "world", "one", "ws", "to", "ly", "fr", "de", "uk", "us", "ca",
    "eu", "in", "tk", "ml", "ga", "cf", "gq", "rest", "bond", "monster",
];

const LONGEST_HOST: usize = 253;
const LONGEST_LABEL: usize = 63;
/// `text` without what hides an address: wide letters, invisible ones, `[.]`,
/// `hxxp`.
pub(super) fn unmasked(text: &str) -> String {
    let is_invisible = |letter: &char| {
        matches!(letter,
            '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}' | '\u{AD}')
    };
    let plain: String = text.nfkc().filter(|letter| !is_invisible(letter)).collect();
    let plain = plain
        .replace("[.]", ".")
        .replace("(.)", ".")
        .replace("{.}", ".");
    let mut out = String::with_capacity(plain.len());
    let mut rest = plain.as_str();
    while let Some(at) = find_ignoring_case(rest, "hxxp") {
        let (before, masked) = rest.split_at(at);
        let after = &masked[4..];
        out.push_str(before);
        let is_address = !ends_with_word(&out)
            && ["://", "s://", "S://"]
                .iter()
                .any(|end| after.starts_with(end));
        out.push_str(if is_address { "http" } else { &masked[..4] });
        rest = after;
    }
    out + rest
}

/// Where `word`, in lower case ASCII, starts in `text`.
fn find_ignoring_case(text: &str, word: &str) -> Option<usize> {
    text.as_bytes()
        .windows(word.len())
        .position(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

fn ends_with_word(text: &str) -> bool {
    text.bytes()
        .last()
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// Where the next `http://` or `https://` starts, and where what follows it does.
pub(super) fn next_scheme(text: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(found) = find_ignoring_case(&text[from..], "http") {
        let starts = from + found;
        let after = &text[starts + 4..];
        let length = match after.as_bytes() {
            [b's' | b'S', b':', b'/', b'/', ..] => 8,
            [b':', b'/', b'/', ..] => 7,
            _ => 0,
        };
        if length > 0 && !ends_with_word(&text[..starts]) {
            return Some((starts, starts + length));
        }
        from = starts + 4;
    }
    None
}

/// The next domain written without a scheme: where it starts and ends.
pub(super) fn next_bare_domain(text: &str) -> Option<(usize, usize)> {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-');
    let mut from = 0;
    while let Some(found) = text[from..].find(is_part) {
        let starts = from + found;
        let length = text[starts..].find(|letter| !is_part(letter));
        let ends = length.map_or(text.len(), |length| starts + length);
        let before = text[..starts].chars().next_back();
        let is_apart =
            before.is_none_or(|letter| !letter.is_alphanumeric() && !matches!(letter, '@' | '_'));
        let goes_on = text[ends..]
            .chars()
            .next()
            .is_some_and(char::is_alphanumeric);
        if is_apart && let Some(length) = domain_length(&text[starts..ends], goes_on) {
            return Some((starts, starts + length));
        }
        from = ends;
    }
    None
}

/// How much of `run`, letters, dots and dashes, is a domain; the most possible.
/// `goes_on` when a letter follows: its last part isn't an ending then.
fn domain_length(run: &str, goes_on: bool) -> Option<usize> {
    let is_label = |label: &str| {
        (1..=LONGEST_LABEL).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    let (mut length, mut found) = (0, None);
    let mut labels = run.split('.').enumerate().peekable();
    while let Some((at, label)) = labels.next() {
        if !is_label(label) {
            break;
        }
        length += label.len();
        let is_cut = goes_on && labels.peek().is_none();
        let ending = label.to_ascii_lowercase();
        if at > 0 && !is_cut && ENDINGS.contains(&ending.as_str()) {
            found = Some(length);
        }
        length += 1;
    }
    found
}

/// A host in lower case, without `www.`, a port nor accents.
fn host_in(written: &str) -> Option<String> {
    let host = written.to_lowercase();
    let host = host.rsplit('@').next().unwrap_or_default();
    let host = match host.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => host,
    };
    let host = host.trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    if !host.contains('.') || host.len() > LONGEST_HOST {
        return None;
    }
    let is_plain = |host: &str| {
        host.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    };
    if is_plain(host) {
        return Some(host.to_string());
    }
    let url = Url::parse(&format!("http://{host}")).ok()?;
    url.host_str()
        .filter(|host| is_plain(host))
        .map(str::to_string)
}

fn is_under(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .is_some_and(|before| before.is_empty() || before.ends_with('.'))
}

/// What a scam is kept under: `go.sedowin.com` is `sedowin.com`, but
/// `promo.vercel.app` stays whole.
fn kept_as(host: &str) -> String {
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

/// The domains of the text that aren't known to be harmless.
pub(super) fn suspicious_domains(text: &str) -> Vec<String> {
    let text = unmasked(text);
    let mut hosts = Vec::new();
    let mut rest = text.as_str();
    while let Some((_, after)) = next_scheme(rest) {
        rest = &rest[after..];
        let ends = |letter: char| letter.is_whitespace() || "/?#<>()[]\"'`".contains(letter);
        hosts.extend(rest.split(ends).next().and_then(host_in));
    }
    let mut rest = text.as_str();
    while let Some((starts, ends)) = next_bare_domain(rest) {
        hosts.extend(host_in(&rest[starts..ends]));
        rest = &rest[ends..];
    }
    let mut suspicious = Vec::new();
    for host in hosts {
        let is_harmless = HARMLESS.iter().any(|domain| is_under(&host, domain));
        let host = kept_as(&host);
        if !is_harmless && !suspicious.contains(&host) {
            suspicious.push(host);
        }
    }
    suspicious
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
