//! Who brought the newcomer, and whom else they brought.
use runique::{
    prelude::*,
    sea_orm::{Condition, PaginatorTrait},
};

use super::{Newcomer, Raised, about, strengthen};
use crate::members::invitations::Invite;
use entities_measures::member_invite as arrival;
use entities_protection::invite_approval_request as approval;
use entities_servers::member_profile as profile;

/// An invitation that brought that many members is a public one: it says nothing of them.
const PUBLIC: u64 = 10;
const APPROVED: &str = "APPROVED";
/// That many suspects brought by the same member are no chance.
const MANY_SUSPECTS: u64 = 3;

pub(super) async fn look(
    newcomer: &Newcomer<'_>,
    invite: &Invite,
    raised: &mut Raised,
) -> Result<(), DbErr> {
    let Newcomer {
        db,
        guild_id,
        data_id,
        user_id,
        ..
    } = *newcomer;
    let code = invite.code.as_str();
    let brought = search!(arrival::Entity => GuildId eq guild_id, InviteCode eq code);
    if brought.count(db).await? >= PUBLIC {
        return Ok(());
    }
    let Some(sponsor) = sponsor_of(db, guild_id, invite).await? else {
        return Ok(());
    };
    if sponsor == user_id {
        return Ok(());
    }

    let label = format!("Invité par <@{sponsor}>");
    raised.add(about("invite_link", 20, &sponsor, label));
    let suspects = |of: Condition| {
        profile::Entity::find()
            .filter(profile::Column::GuildId.eq(data_id))
            .filter(profile::Column::IsSuspectedDc.eq(true))
            .filter(of)
            .count(db)
    };
    let themselves = Condition::all().add(profile::Column::UserId.eq(sponsor.as_str()));
    if suspects(themselves).await? > 0 {
        strengthen(raised, &sponsor, 25);
    }

    let others = brought_by(db, guild_id, &sponsor).await?;
    if !others.is_empty() {
        let them = Condition::all().add(profile::Column::UserId.is_in(others));
        let count = suspects(them).await?;
        if count >= MANY_SUSPECTS {
            let label = format!("L'inviteur <@{sponsor}> a déjà invité {count} membres suspects");
            raised.add(about("same_inviter_multiple", 20, &sponsor, label));
        }
    }
    if brought_by(db, guild_id, user_id).await?.contains(&sponsor) {
        let label = format!("Boucle d'invitation avec <@{sponsor}>");
        raised.add(about("invite_loop", 40, &sponsor, label));
    }
    Ok(())
}

/// Who asked for the invitation when the staff approved it: the bot made it for them. Any
/// other one made by a bot names nobody.
async fn sponsor_of(db: &ADb, guild_id: &str, invite: &Invite) -> Result<Option<String>, DbErr> {
    let code = invite.code.as_str();
    let asked = search!(approval::Entity =>
        GuildId eq guild_id, Status eq APPROVED, ApprovedInviteCode eq code);
    if let Some(asked) = asked.first(db).await? {
        return Ok(Some(asked.creator_id));
    }
    let by_hand = invite.inviter.as_ref().filter(|inviter| !inviter.is_bot);
    Ok(by_hand.map(|inviter| inviter.id.clone()))
}

/// Those who came by an invitation of `sponsor`, or by one the bot made for them.
async fn brought_by(db: &ADb, guild_id: &str, sponsor: &str) -> Result<HashSet<String>, DbErr> {
    let codes: Vec<String> = approval::Entity::find()
        .filter(approval::Column::GuildId.eq(guild_id))
        .filter(approval::Column::CreatorId.eq(sponsor))
        .filter(approval::Column::Status.eq(APPROVED))
        .filter(approval::Column::ApprovedInviteCode.is_not_null())
        .select_only()
        .column(approval::Column::ApprovedInviteCode)
        .into_tuple()
        .all(db)
        .await?;
    let mut theirs = Condition::any().add(arrival::Column::InviterId.eq(sponsor));
    if !codes.is_empty() {
        theirs = theirs.add(arrival::Column::InviteCode.is_in(codes));
    }
    let brought: Vec<String> = arrival::Entity::find()
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(theirs)
        .select_only()
        .column(arrival::Column::UserId)
        .distinct()
        .into_tuple()
        .all(db)
        .await?;
    Ok(brought.into_iter().collect())
}
