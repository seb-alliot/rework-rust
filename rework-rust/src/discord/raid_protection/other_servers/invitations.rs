//! Where an invitation leads, kept for an hour: those of a raid come back all the time.
// Bot: otherServersFilter.ts, `resolveInvite`.
use runique::prelude::{Arc, Duration, LazyLock, tracing};

use base_discord::{
    requests::recent::Recent,
    server_content::invitations::{Invitation, read_one},
};

const KEPT_FOR: Duration = Duration::from_secs(60 * 60);
const MOST_KEPT: usize = 5000;
/// As Discord numbers them.
const TO_A_GROUP: u8 = 1;
const TO_A_FRIEND: u8 = 2;

pub(super) enum Leads {
    ToServer { id: String, name: String },
    ToFriends,
    Nowhere,
}

/// By code, whose capitals count.
static KNOWN: LazyLock<Recent<Leads>> =
    LazyLock::new(|| Recent::new(KEPT_FOR, KEPT_FOR).keeping_at_most(MOST_KEPT));

/// An invitation Discord doesn't tell about counts as one that leads nowhere, until it does.
pub(super) async fn followed(code: &str) -> Arc<Leads> {
    let asked = async {
        let read = read_one(code).await;
        read.map(|invitation| invitation.map_or(Leads::Nowhere, end_of))
    };
    KNOWN.get(code, false, asked).await.unwrap_or_else(|error| {
        tracing::warn!(%error, code, "invitation illisible");
        Arc::new(Leads::Nowhere)
    })
}

fn end_of(invitation: Invitation) -> Leads {
    match (invitation.kind, invitation.guild) {
        (TO_A_GROUP | TO_A_FRIEND, _) => Leads::ToFriends,
        (_, Some(server)) => Leads::ToServer {
            id: server.id,
            name: server.name.unwrap_or_default(),
        },
        (_, None) => Leads::Nowhere,
    }
}
