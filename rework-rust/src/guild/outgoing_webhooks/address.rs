//! Where a webhook may be sent. An administrator of a server writes the address:
//! unchecked, it would reach the bot's own network, its database for one.
use std::{
    error::Error,
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

use reqwest::{
    Url,
    dns::{Addrs, Name, Resolve, Resolving},
};
use runique::tokio::net::lookup_host;

use super::failure_texts;
use base_writing::sent_values::length;

const LONGEST: usize = 2048;
/// Names that only mean something inside a network.
const INSIDE: [&str; 3] = [".localhost", ".local", ".internal"];

/// The address `sent`, as it is saved. The error is the text that says why it is
/// refused.
pub fn checked(sent: &str) -> Result<Url, &'static str> {
    let sent = sent.trim();
    if sent.is_empty() {
        return Err("api.webhook_url_missing");
    }
    if length(sent) > LONGEST {
        return Err("api.webhook_url_long");
    }
    let url = Url::parse(sent).map_err(|_| "api.webhook_url_invalid")?;
    if url.scheme() != "https" {
        return Err("api.webhook_url_https");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("api.webhook_url_credentials");
    }
    // The usual port isn't given.
    if url.port().is_some() {
        return Err("api.webhook_url_port");
    }
    let host = url.host_str().unwrap_or_default();
    let host = host.trim_start_matches('[').trim_end_matches(']');
    // `localhost.` is the same name as `localhost`.
    let host = host.trim_end_matches('.');
    let is_inside = host.is_empty()
        || host == "localhost"
        || INSIDE.iter().any(|end| host.ends_with(end))
        || host.parse().is_ok_and(is_internal);
    if is_inside {
        return Err("api.webhook_url_internal");
    }
    // Discord expects its own messages there, and would refuse each event.
    let is_discord = ["discord.com", "discordapp.com"].iter().any(|domain| {
        host.strip_suffix(domain)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    });
    if is_discord && url.path().starts_with("/api/webhooks") {
        return Err("api.webhook_url_discord");
    }
    Ok(url)
}

/// Why a name leads nowhere a webhook may go. Written as the log of the
/// deliveries keeps it.
#[derive(Debug)]
pub enum Unreachable {
    /// Nobody knows this name, or not right now.
    Unknown(String),
    Internal,
}

impl fmt::Display for Unreachable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(host) => f.write_str(&failure_texts::kept_with(
                "api.webhook_failed_unknown_domain",
                host,
            )),
            Self::Internal => {
                f.write_str(&failure_texts::kept("api.webhook_failed_internal_domain"))
            }
        }
    }
}

impl Error for Unreachable {}

/// Finds the address behind a name for the connection itself: checked before,
/// the name could answer another one a moment later.
pub struct OnlyPublic;

impl Resolve for OnlyPublic {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let host = name.as_str();
            let unknown = || Unreachable::Unknown(host.to_string());
            let found: Vec<SocketAddr> = lookup_host((host, 0))
                .await
                .map_err(|_| unknown())?
                .collect();
            if found.is_empty() {
                return Err(unknown().into());
            }
            if found.iter().any(|address| is_internal(address.ip())) {
                return Err(Unreachable::Internal.into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// Whether the address belongs to a private network, or to nobody.
fn is_internal(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_internal_v4(address),
        IpAddr::V6(address) => is_internal_v6(address),
    }
}

fn is_internal_v4(address: Ipv4Addr) -> bool {
    match address.octets() {
        [0 | 10 | 127, ..] | [169, 254, ..] | [192, 168, ..] | [198, 18 | 19, ..] => true,
        // Not the rest of 192.0: real sites are there, WordPress.com's among them.
        [192, 0, third, _] => matches!(third, 0 | 2),
        // Shared by an operator's customers.
        [100, second, ..] => (64..=127).contains(&second),
        [172, second, ..] => (16..=31).contains(&second),
        // For groups, or reserved.
        [first, ..] => first >= 224,
    }
}

fn is_internal_v6(address: Ipv6Addr) -> bool {
    let v4 = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        is_internal_v4(Ipv4Addr::new(a, b, c, d))
    };
    match address.segments() {
        // An IPv4 address written as an IPv6 one, in each of the ways to do it.
        // `::` and `::1` are among them.
        [0, 0, 0, 0, 0, 0 | 0xffff, high, low]
        | [0, 0, 0, 0, 0xffff, 0, high, low]
        | [0x64, 0xff9b, 0, 0, 0, 0, high, low]
        | [0x2002, high, low, ..] => v4(high, low),
        // Translated inside a network, or through a relay.
        [0x64, 0xff9b, 1, ..] | [0x2001, 0, ..] => true,
        // Local to a site or to a link, or for groups.
        [first, ..] => {
            first & 0xfe00 == 0xfc00 || first & 0xff80 == 0xfe80 || first & 0xff00 == 0xff00
        }
    }
}
