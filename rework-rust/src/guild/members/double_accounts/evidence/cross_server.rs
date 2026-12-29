//! The links the staff of other servers made between accounts. Only between servers of
//! one instance that all share what they decide; who made the link is never told.
// Bot: crossServerLinkService.ts; crossServerSanctionService.ts, `getSharingSiblingGuildIds`.
use runique::sea_orm::{Condition, DerivePartialModel};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::signals::Signal;
use entities_sanctions::linked_account::{
    Column, Entity, LinkedAccountStatus as Status, LinkedAccountType as Kind,
};
use entities_servers::guild;
use guild_moderation::bot_texts::said;

const MOST_SERVERS: u64 = 200;
const MOST_LINKS: u64 = 400;
pub(crate) const MOST_SHOWN: usize = 12;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Row {
    guild_id: String,
    user1_id: String,
    user2_id: String,
    kind: Kind,
    status: Status,
    reason: Option<String>,
    created_at: NaiveDateTime,
}

/// A link another server made.
#[derive(Clone)]
pub(crate) struct Elsewhere {
    pub guild_id: String,
    pub kind: Kind,
    pub status: Status,
    pub reason: Option<String>,
    pub linked_at: NaiveDateTime,
}

/// An account linked elsewhere to the one asked about, and where.
pub(crate) struct Partner {
    pub user_id: String,
    pub links: Vec<Elsewhere>,
}

impl Partner {
    pub fn server_count(&self) -> usize {
        let servers: HashSet<&str> = self.links.iter().map(|link| &*link.guild_id).collect();
        servers.len()
    }

    pub fn made_by_hand(&self) -> usize {
        let by_hand = |link: &&Elsewhere| matches!(link.kind, Kind::Manual);
        self.links.iter().filter(by_hand).count()
    }

    /// What the links weigh, out of 100: the most convincing for most of it, and more for
    /// each of the others.
    pub fn score(&self) -> i64 {
        const FIRST: f64 = 40.0;
        const OTHERS: f64 = 18.0;
        const MOST: f64 = 85.0;

        let mut weights: Vec<f64> = self.links.iter().map(weight).collect();
        weights.sort_by(|a, b| b.total_cmp(a));
        let Some((first, others)) = weights.split_first() else {
            return 0;
        };
        let sum = FIRST * first + OTHERS * others.iter().sum::<f64>();
        sum.round().min(MOST) as i64
    }
}

/// A link the bot made is its detection played again elsewhere: counted like a person's,
/// servers would confirm each other's guesses.
fn weight(link: &Elsewhere) -> f64 {
    match (&link.status, &link.kind) {
        (Status::Rejected, _) => 0.0,
        (Status::Validated, Kind::Manual) => 1.0,
        (Status::Validated, Kind::Automatic) => 0.6,
        (Status::Pending, Kind::Manual) => 0.5,
        (Status::Pending, Kind::Automatic) => 0.3,
    }
}

/// The servers that share what they decide with `guild_id`; `None` when it doesn't share.
pub(crate) async fn sharing_servers(
    db: &ADb,
    guild_id: &str,
) -> Result<Option<Vec<String>>, DbErr> {
    let own: Option<(Option<String>, bool)> = guild::Entity::find()
        .filter(guild::Column::Id.eq(guild_id))
        .select_only()
        .columns([
            guild::Column::InstanceId,
            guild::Column::CrossServerSanctionsEnabled,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((instance, true)) = own else {
        return Ok(None);
    };
    let of_instance = match instance {
        Some(instance) => guild::Column::InstanceId.eq(instance),
        None => guild::Column::InstanceId.is_null(),
    };
    let servers = guild::Entity::find()
        .filter(of_instance)
        .filter(guild::Column::CrossServerSanctionsEnabled.eq(true))
        .filter(guild::Column::Id.ne(guild_id))
        .order_by_asc(guild::Column::Id)
        .limit(MOST_SERVERS)
        .select_only()
        .column(guild::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    Ok(Some(servers))
}

/// The accounts linked elsewhere to each of `user_ids`, by identifier; `None` when the
/// server doesn't share.
pub(crate) async fn partners(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<Option<HashMap<String, Vec<Partner>>>, DbErr> {
    let Some(servers) = sharing_servers(db, guild_id).await? else {
        return Ok(None);
    };
    let mut found: HashMap<String, Vec<Partner>> = HashMap::new();
    if servers.is_empty() || user_ids.is_empty() {
        return Ok(Some(found));
    }
    let about_them = Condition::any()
        .add(Column::User1Id.is_in(user_ids.iter().copied()))
        .add(Column::User2Id.is_in(user_ids.iter().copied()));
    let rows: Vec<Row> = Entity::find()
        .filter(Column::GuildId.is_in(servers))
        .filter(Column::Status.ne(Status::Rejected))
        .filter(about_them)
        .order_by_desc(Column::CreatedAt)
        .limit(MOST_LINKS * user_ids.len() as u64)
        .into_partial_model()
        .all(db)
        .await?;
    let asked: HashSet<&str> = user_ids.iter().copied().collect();
    for row in rows {
        if row.user1_id == row.user2_id {
            continue;
        }
        let link = Elsewhere {
            guild_id: row.guild_id,
            kind: row.kind,
            status: row.status,
            reason: row.reason,
            linked_at: row.created_at,
        };
        let ends = [
            (&row.user1_id, &row.user2_id),
            (&row.user2_id, &row.user1_id),
        ];
        for (user_id, other) in ends {
            if !asked.contains(user_id.as_str()) {
                continue;
            }
            let partners = found.entry(user_id.clone()).or_default();
            match partners.iter_mut().find(|known| known.user_id == *other) {
                Some(known) => known.links.push(link.clone()),
                None => partners.push(Partner {
                    user_id: other.clone(),
                    links: vec![link.clone()],
                }),
            }
        }
    }
    Ok(Some(found))
}

/// A signal for each account linked elsewhere, the best confirmed first.
pub(super) fn signals(lang: Lang, partners: &[Partner]) -> Vec<Signal> {
    let counted = |name: &str, count: usize| {
        let number = if count > 1 { "many" } else { "one" };
        let key = format!("y5_crossServerLinkService_{name}_{number}");
        said(lang, &key, &[("count", &count.to_string())])
    };
    let mut signals: Vec<Signal> = partners
        .iter()
        .filter(|partner| partner.score() > 0)
        .map(|partner| {
            let servers = partner.server_count();
            let is_validated = |link: &&Elsewhere| matches!(link.status, Status::Validated);
            let validated = partner.links.iter().filter(is_validated).count();
            let number = if servers > 1 { "many" } else { "one" };
            Signal {
                kind: "cross_server_link",
                score: partner.score(),
                label: said(
                    lang,
                    &format!("y5_crossServerLinkService_label_{number}"),
                    &[("user", &partner.user_id), ("count", &servers.to_string())],
                ),
                detail: Some(said(
                    lang,
                    "y5_crossServerLinkService_detail",
                    &[
                        ("servers", &counted("server", servers)),
                        ("validated", &counted("validated", validated)),
                        ("manual", &counted("manual", partner.made_by_hand())),
                    ],
                )),
                matched_user_id: Some(partner.user_id.clone()),
            }
        })
        .collect();
    signals.sort_by_key(|signal| std::cmp::Reverse(signal.score));
    signals.truncate(MOST_SHOWN);
    signals
}
