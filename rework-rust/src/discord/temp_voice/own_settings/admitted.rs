//! Whom the owner of a channel could ban or trust by hand: saved settings do no more.
use runique::prelude::{Arc, tracing};

use base_discord::{
    requests::a_few_at_once,
    server_content::server::{self, Member},
};
use guild_temp_voice::acting::{MemberAction, Role, StaffRights, Target, may_act_on};

use crate::around::Around;

const MOST_AT_ONCE: usize = 5;

pub struct Admitted {
    pub id: String,
    member: Arc<Option<Member>>,
}

impl Admitted {
    /// `None` for someone who left the server.
    pub fn on_server(&self) -> Option<&Member> {
        (*self.member).as_ref()
    }
}

/// Those of `ids` that `action` accepts from the owner: no bot, and nobody of the staff to
/// ban. Someone banned stays so once they left; someone trusted is left out then, as the
/// category decides on the member. One who can't be read is left out: they may be staff.
pub async fn admitted(
    around: &Around,
    owner_id: &str,
    ids: &[String],
    action: MemberAction,
) -> Vec<Admitted> {
    let asked = ids.iter().map(|id| {
        let (guild_id, id) = (around.guild_id.clone(), id.clone());
        async move {
            let member = server::member(&guild_id, &id).await;
            (id, member)
        }
    });
    let read = a_few_at_once(MOST_AT_ONCE, asked.collect()).await;
    let found = read.into_iter().filter_map(|(id, member)| {
        let member = member.inspect_err(|error| {
            tracing::warn!(%error, member_id = id, "membre des réglages vocaux illisible");
        });
        Some(Admitted {
            id,
            member: member.ok()?,
        })
    });
    let mut admitted: Vec<Admitted> = found
        .filter(|one| is_accepted(around, owner_id, one, action))
        .collect();
    // In the order they were saved.
    admitted.sort_by_key(|one| ids.iter().position(|id| *id == one.id));
    admitted
}

fn is_accepted(around: &Around, owner_id: &str, one: &Admitted, action: MemberAction) -> bool {
    let is_owner = one.id == owner_id;
    let Some(member) = one.on_server() else {
        return action == MemberAction::Ban && !is_owner;
    };
    let target = Target {
        name: None,
        is_staff: around.is_protected(member),
        is_owner,
        is_oneself: is_owner,
        is_in_channel: false,
        is_trusted: false,
    };
    let no_limit = StaffRights::default();
    !member.user.bot && may_act_on(Role::Owner, action, &no_limit, &target, around.lang).is_ok()
}
