//! Giving a linked account the sanction of another one.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{
    super::{Deed, Order, Person, Reach, Source, apply, follow_ups::tell_of_copies, jail},
    accounts_of, announced, settings_of,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::{data_server::data_server, db::now};
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, User},
};
use base_web::response::Failure;
use entities_sanctions::sanction::{ActiveModel, Column, Entity, Model, SanctionType};

/// A week: what a softban removes on a linked account.
const ERASED_BY_SOFTBAN: u32 = 7 * 24 * 3600;

/// Copies a sanction just given to every other account of the member, if the server
/// copies its kind, and tells the staff once for all of them.
pub(crate) async fn copy_to_all(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    given: &Model,
    evidence_links: &[String],
) {
    // A copy goes no further.
    if given
        .group_id
        .as_ref()
        .is_some_and(|group| *group != given.id)
    {
        return;
    }
    let others = async {
        if !settings_of(db, guild_id).await?.copies(&given.kind) {
            return Ok(Vec::new());
        }
        let links_data_id = data_server(db, guild_id).await;
        let mut accounts = accounts_of(db, &links_data_id, &given.target_user_id).await?;
        accounts.retain(|id| *id != given.target_user_id);
        Ok::<_, DbErr>(accounts)
    };
    let others = match others.await {
        Ok(others) if others.is_empty() => return,
        Ok(others) => others,
        Err(error) => {
            tracing::warn!(%error, guild_id, "comptes liés d'un membre sanctionné non lus");
            return;
        }
    };

    let reason = format!("[Comptes liés] {}", given.reason);
    let (mut names, mut touched, mut left) = (Vec::new(), Vec::new(), Vec::new());
    for user_id in others {
        let copy = Copying {
            guild_id,
            data_id,
            first: given,
            reason: &reason,
            evidence_links,
        };
        match copy.to(db, &user_id).await {
            Ok(Some(copy)) => {
                names.push(copy.target_tag.unwrap_or_else(|| user_id.clone()));
                touched.push(user_id);
            }
            Ok(None) => left.push(user_id),
            Err(error) => {
                tracing::error!(
                    ?error,
                    guild_id,
                    user_id,
                    "sanction non copiée sur un compte lié"
                );
                left.push(user_id);
            }
        }
    }
    tell_pages(guild_id, live_updates::SANCTIONS);
    tell_of_copies(db, guild_id, given, &names).await;
    announced::publish(db, guild_id, given, &touched, &left, announced::Why::Copied).await;
}

pub(super) struct Copying<'a> {
    pub guild_id: &'a str,
    pub data_id: &'a str,
    pub first: &'a Model,
    pub reason: &'a str,
    pub evidence_links: &'a [String],
}

impl Copying<'_> {
    /// Gives the sanction to `user_id`, once for each group. `None` when there was
    /// nothing to do: already given, over, or a member who left when they have to be
    /// there.
    pub(super) async fn to(&self, db: &ADb, user_id: &str) -> Result<Option<Model>, Failure> {
        let first = self.first;
        if user_id == first.target_user_id {
            return Ok(None);
        }
        let group_id = self.group_id(db).await?;
        let given = search!(Entity =>
            GuildId eq self.data_id, TargetUserId eq user_id, GroupId eq group_id)
        .count(db)
        .await?;
        let left = first.expires_at.map(|end| end - now());
        if given > 0 || left.is_some_and(|left| left <= TimeDelta::zero()) {
            return Ok(None);
        }

        let (server, member) = tokio::try_join!(
            server::server(self.guild_id),
            server::ask_member(self.guild_id, user_id),
        )?;
        let Some(server) = (*server).as_ref() else {
            return Ok(None);
        };
        // Discord would refuse on an administrator anyway.
        let is_untouchable = member
            .as_ref()
            .is_some_and(|member| server.is_owner(member) || server.grants(member, ADMINISTRATOR));
        if is_untouchable {
            return Ok(None);
        }
        let deed = match first.kind {
            SanctionType::Warn => Deed::Warn {
                weight: Some(first.weight),
            },
            // An absent account is banned too, not to come back.
            SanctionType::Ban | SanctionType::TempBan => Deed::Ban {
                lasts: left.filter(|_| matches!(first.kind, SanctionType::TempBan)),
                erased_seconds: 0,
            },
            _ if member.is_none() => return Ok(None),
            SanctionType::Kick => Deed::Kick,
            SanctionType::Softban => Deed::Softban {
                erased_seconds: ERASED_BY_SOFTBAN,
            },
            SanctionType::Timeout => match left {
                Some(lasts) => Deed::TimeOut { lasts },
                None => return Ok(None),
            },
            SanctionType::Jail if jail::is_set_up(db, self.guild_id).await? => Deed::Jail {
                lasts: left,
                source: Source::LinkedAccount,
            },
            SanctionType::Jail => return Ok(None),
        };

        let target = match &member {
            Some(member) => Person::from(member),
            None => {
                let account = server::ask_user(user_id).await.ok().flatten();
                let unknown = || format!("Utilisateur inconnu ({user_id})");
                Person::new(user_id, account.as_ref().map_or_else(unknown, User::tag))
            }
        };
        let tag = first.moderator_tag.as_ref();
        let moderator = Person::new(
            &first.moderator_user_id,
            tag.unwrap_or(&first.moderator_user_id),
        );
        let is_by_hand = matches!(deed, Deed::TimeOut { .. } | Deed::Jail { .. });
        let order = Order {
            guild_id: self.guild_id,
            target: &target,
            moderator: &moderator,
            reason: self.reason,
            reason_on_discord: (!is_by_hand).then_some(self.reason),
            evidence_links: self.evidence_links,
            reach: Reach::Copy {
                group_id: Some(group_id),
            },
        };
        apply(db, order, deed).await
    }

    /// The first sanction carries its own identifier once it has copies.
    async fn group_id(&self, db: &ADb) -> Result<&str, DbErr> {
        let first = self.first;
        if let Some(group_id) = &first.group_id {
            return Ok(group_id);
        }
        let carried = ActiveModel {
            group_id: Set(Some(first.id.clone())),
            ..Default::default()
        };
        Entity::update_many()
            .set(carried)
            .filter(Column::Id.eq(first.id.as_str()))
            .filter(Column::GroupId.is_null())
            .exec(db)
            .await?;
        Ok(&first.id)
    }
}
