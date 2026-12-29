//! Two accounts verified from one place, one device, or with the same other accounts.
// Bot: dc/technicalSignals.ts.
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::Lang,
    utils::aliases::ADb,
};

use super::signal;
use crate::double_accounts::evidence::signals::Signal;
use entities_protection::security_verification::{Column, Entity};

/// What tells a device from another, among what it says of itself.
const TELLING: [&str; 8] = [
    "userAgent",
    "platform",
    "timezone",
    "language",
    "screen",
    "canvas",
    "webgl",
    "fingerprint",
];

/// The latest verification of an account.
pub(super) struct Verified {
    address: Option<String>,
    device: Option<Map<String, Value>>,
    accounts: HashSet<String>,
}

type Row = (String, Option<String>, Option<Value>, Option<Value>);

pub(super) async fn answers_of(
    db: &ADb,
    guild_id: &str,
    accounts: &[&str],
) -> Result<HashMap<String, Verified>, DbErr> {
    let rows: Vec<Row> = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.is_in(accounts.iter().copied()))
        .order_by_asc(Column::CreatedAt)
        .select_only()
        .columns([
            Column::UserId,
            Column::IpAddress,
            Column::DeviceInfo,
            Column::Connections,
        ])
        .into_tuple()
        .all(db)
        .await?;
    // The latest replaces the earlier ones.
    let answers = rows.into_iter().map(|(user_id, address, device, linked)| {
        let verified = Verified {
            address: address.filter(|address| !address.is_empty()),
            device: device.and_then(telling_parts),
            accounts: linked.as_ref().map(accounts_in).unwrap_or_default(),
        };
        (user_id, verified)
    });
    Ok(answers.collect())
}

/// What a device says of itself; only the telling parts when it has some of them.
fn telling_parts(device: Value) -> Option<Map<String, Value>> {
    let Value::Object(said) = device else {
        return None;
    };
    let telling: Map<String, Value> = TELLING
        .iter()
        .filter_map(|name| Some(((*name).to_string(), said.get(*name)?.clone())))
        .collect();
    let kept = if telling.is_empty() { said } else { telling };
    Some(kept).filter(|kept| !kept.is_empty())
}

/// The Steam, Spotify and other accounts linked to the Discord one.
fn accounts_in(linked: &Value) -> HashSet<String> {
    let first_of = |account: &Value, names: &[&str]| {
        let value = names.iter().find_map(|name| {
            let value = account.get(*name)?;
            (!value.is_null()).then_some(value)
        })?;
        let written = match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        Some(written).filter(|written| !written.is_empty())
    };
    let accounts = linked.as_array().into_iter().flatten();
    accounts
        .filter_map(|account| {
            let kind = first_of(account, &["type", "provider"])?;
            let id = first_of(account, &["id", "accountId", "name"])?;
            Some(format!("{kind}:{id}"))
        })
        .collect()
}

/// The network of an address: /24 for IPv4, /64 for IPv6.
fn network_of(address: &str) -> Option<String> {
    if address.contains('.') {
        let parts: Vec<&str> = address.split('.').collect();
        if let [a, b, c, _] = parts[..] {
            return Some(format!("{a}.{b}.{c}.0/24"));
        }
    }
    address.contains(':').then(|| {
        let parts: Vec<&str> = address.split(':').take(4).collect();
        format!("{}::/64", parts.join(":"))
    })
}

pub(super) fn signals(
    lang: Lang,
    answers: &HashMap<String, Verified>,
    user_id: &str,
    others: &[&str],
) -> Vec<Signal> {
    let Some(own) = answers.get(user_id) else {
        return Vec::new();
    };
    let own_network = own.address.as_deref().and_then(network_of);
    let mut signals = Vec::new();
    for other in others {
        let Some(theirs) = answers.get(*other) else {
            continue;
        };
        let raise = |kind, score, words, more: &[(&str, String)]| {
            let mut about = more.to_vec();
            about.push(("user", (*other).to_string()));
            signal(lang, kind, score, words, other, &about)
        };
        if own.device.is_some() && own.device == theirs.device {
            signals.push(raise("device_fingerprint", 55.0, "y3_tech_device", &[]));
        }
        let their_network = theirs.address.as_deref().and_then(network_of);
        if own.address.is_some() && own.address == theirs.address {
            signals.push(raise("shared_ip", 45.0, "y3_tech_ip", &[]));
        } else if let Some(network) = own_network
            .as_ref()
            .filter(|_| own_network == their_network)
        {
            let about = [("subnet", network.clone())];
            signals.push(raise("ip_subnet", 18.0, "y3_tech_subnet", &about));
        }
        let common = own.accounts.intersection(&theirs.accounts).count();
        if common > 0 {
            let score = (25 + common * 15).min(50) as f64;
            let about = [("count", common.to_string())];
            signals.push(raise("oauth_connections", score, "y3_tech_oauth", &about));
        }
    }
    signals
}
