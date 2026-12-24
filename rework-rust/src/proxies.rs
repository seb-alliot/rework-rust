//! The proxies in front of Kotbo, whose `X-Forwarded-For` is believed.
use runique::middleware::config::TrustedProxiesConfig;

/// Cloudflare's addresses, from <https://www.cloudflare.com/ips/>
/// (read on 2026-12-24).
const CLOUDFLARE: [&str; 22] = [
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

/// The proxy next to the server (nginx, Docker), then Cloudflare. The one
/// beside the server writes Cloudflare's address last in the header: without
/// these ranges it would be taken for the visitor's, and visitors would share
/// one rate limit.
pub fn config(proxies: TrustedProxiesConfig) -> TrustedProxiesConfig {
    CLOUDFLARE
        .iter()
        .fold(proxies.private_networks(), |proxies, range| {
            proxies.cidr(range)
        })
}
