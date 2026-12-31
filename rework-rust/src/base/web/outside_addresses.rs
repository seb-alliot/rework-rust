//! The addresses somebody types for the bot to reach: unchecked, one would lead into the
//! bot's own network, to its database for one.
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

/// Names that only mean something inside a network.
const INSIDE: [&str; 3] = [".localhost", ".local", ".internal"];

/// The name or the number the address leads to, as it is compared.
pub fn host_of(url: &Url) -> &str {
    let host = url.host_str().unwrap_or_default();
    let host = host.trim_start_matches('[').trim_end_matches(']');
    // `localhost.` is the same name as `localhost`.
    host.trim_end_matches('.')
}

/// Whether `host` says by itself that it is inside a network. Any other name is checked by
/// [`OnlyPublic`], which a number never goes through.
pub fn is_inside(host: &str) -> bool {
    host.is_empty()
        || host == "localhost"
        || INSIDE.iter().any(|end| host.ends_with(end))
        || host.parse().is_ok_and(is_internal)
}

/// Why a name leads nowhere the bot may go.
#[derive(Debug)]
pub enum Unreachable {
    /// Nobody knows this name, or not right now.
    Unknown(String),
    Internal,
}

impl fmt::Display for Unreachable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(host) => write!(f, "nobody knows the name {host}"),
            Self::Internal => f.write_str("the address is inside a network"),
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
