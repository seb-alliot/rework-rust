//! What a sanction brings once it is in the record: the report to fill in, the people
//! told, and the accounts and servers it goes on to.
mod notices;
mod other_servers;
pub(super) mod report;

use runique::prelude::*;

use super::{Deed, Order, Person, Reach, Source, linked_accounts};
use crate::{asked_verifications::threshold, ban_appeals::contest_notice};
use base_bot::told::cascade;
use entities_sanctions::sanction;

pub(super) use notices::tell_of_copies;

/// Nothing here can undo the sanction: what fails is logged.
pub(super) async fn follow(
    db: &ADb,
    data_id: &str,
    order: Order<'_>,
    deed: Deed,
    given: &sanction::Model,
) {
    report::open(db, data_id, order, given).await;
    if !order.reach.is_copy() {
        notices::tell_staff(db, order, given).await;
    }
    if matches!(deed, Deed::Warn { .. }) {
        notices::tell_warned(db, order).await;
    }
    if matches!(order.reach, Reach::Everywhere) {
        let going = Going {
            guild_id: order.guild_id.to_string(),
            data_id: data_id.to_string(),
            target: order.target.clone(),
            evidence_links: order.evidence_links.to_vec(),
            deed,
            given: given.clone(),
        };
        // The copies are told of as sanctions: an automation that answers them stops there.
        let depth = cascade::current();
        tokio::spawn(cascade::at(depth, go_everywhere(db.clone(), going)));
    }
}

struct Going {
    guild_id: String,
    data_id: String,
    target: Person,
    evidence_links: Vec<String>,
    deed: Deed,
    given: sanction::Model,
}

/// Boxed: a copy given to a linked account is itself a sanction, and comes back here.
fn go_everywhere(db: ADb, going: Going) -> BoxFuture<'static, ()> {
    Box::pin(async move {
        let Going {
            guild_id,
            data_id,
            target,
            evidence_links,
            deed,
            given,
        } = going;
        let is_quarantine = matches!(deed, Deed::Jail { .. });
        if !is_quarantine {
            other_servers::tell(&db, &guild_id, &given).await;
        }
        // Only a quarantine the staff decided follows the member: the filters aim at one
        // account.
        let follows_member = match deed {
            Deed::Jail { source, .. } => source == Source::Manual,
            _ => true,
        };
        if follows_member {
            linked_accounts::copy_to_all(&db, &guild_id, &data_id, &given, &evidence_links).await;
        }
        if matches!(deed, Deed::Warn { .. }) {
            threshold::check(&db, &guild_id, &data_id, &target).await;
        }
        if matches!(
            deed,
            Deed::Warn { .. } | Deed::TimeOut { .. } | Deed::Jail { .. }
        ) {
            contest_notice::tell(&db, &guild_id, &given).await;
        }
    })
}
