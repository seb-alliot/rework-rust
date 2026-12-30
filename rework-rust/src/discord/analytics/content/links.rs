//! The sites a message sends to, and where its moving pictures come from.
use reqwest::Url;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GifSource {
    Tenor,
    Giphy,
    Upload,
    Other,
}

/// What an address leads to.
pub(super) enum Link {
    Gif(GifSource),
    Site(String),
}

/// `None` for an address nobody can read, and for one without a name.
pub(super) fn read(address: &str) -> Option<Link> {
    let url = Url::parse(address).ok()?;
    let host = url.host_str()?.to_lowercase();
    let path = url.path().to_lowercase();
    match gif_source(&host, &path) {
        Some(source) => Some(Link::Gif(source)),
        None => site(&host, &path).map(Link::Site),
    }
}

fn gif_source(host: &str, path: &str) -> Option<GifSource> {
    if host == "tenor.com" || host.ends_with(".tenor.com") {
        Some(GifSource::Tenor)
    } else if host == "giphy.com" || host.ends_with(".giphy.com") || host == "gph.is" {
        Some(GifSource::Giphy)
    } else {
        path.ends_with(".gif").then_some(GifSource::Other)
    }
}

/// The name a site is counted under: without what comes before it, and the same for all its
/// addresses.
fn site(host: &str, path: &str) -> Option<String> {
    let start = ["www.", "m.", "mobile."];
    let host = start
        .into_iter()
        .find_map(|start| host.strip_prefix(start))
        .unwrap_or(host);
    let host = host.strip_suffix('.').unwrap_or(host);
    if !host.contains('.') || host.contains(':') || is_number(host) {
        return None;
    }
    let is_discord = host == "discord.com" || host == "discordapp.com";
    if host == "discord.gg" || (is_discord && path.starts_with("/invite/")) {
        return Some("discord.gg".to_string());
    }
    if let Some(same) = same_as(host) {
        return Some(same.to_string());
    }
    let bought = last_parts(host, 2);
    let bought = if is_shared_ending(bought) {
        last_parts(host, 3)
    } else {
        bought
    };
    Some(same_as(bought).unwrap_or(bought).to_string())
}

/// Four numbers instead of a name.
fn is_number(host: &str) -> bool {
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    host.split('.').count() == 4 && host.split('.').all(is_digits)
}

fn last_parts(host: &str, how_many: usize) -> &str {
    let dots = host.rmatch_indices('.');
    let mut dots = dots.skip(how_many - 1);
    dots.next().map_or(host, |(at, _)| &host[at + 1..])
}

fn same_as(host: &str) -> Option<&'static str> {
    Some(match host {
        "youtu.be" | "music.youtube.com" => "youtube.com",
        "twitter.com" | "fxtwitter.com" | "vxtwitter.com" | "fixupx.com" | "fixvx.com" => "x.com",
        "redd.it" => "reddit.com",
        "vm.tiktok.com" | "vt.tiktok.com" => "tiktok.com",
        "ddinstagram.com" | "instagr.am" => "instagram.com",
        "open.spotify.com" | "spoti.fi" => "spotify.com",
        "discordapp.com" | "discord.new" | "media.discordapp.net" | "cdn.discordapp.com" => {
            "discord.com"
        }
        "store.steampowered.com" | "steamcommunity.com" => "steampowered.com",
        "gph.is" => "giphy.com",
        _ => return None,
    })
}

/// An ending many sites share: theirs is one part longer.
fn is_shared_ending(ending: &str) -> bool {
    matches!(
        ending,
        "co.uk"
            | "org.uk"
            | "ac.uk"
            | "gov.uk"
            | "com.au"
            | "net.au"
            | "co.jp"
            | "co.nz"
            | "com.br"
            | "com.mx"
            | "co.in"
            | "gouv.fr"
            | "asso.fr"
            | "com.tr"
            | "co.kr"
            | "com.cn"
            | "com.ar"
    )
}
