//! What the member may do in a list.
use runique::{prelude::*, utils::aliases::ADb};

use super::{LISTS, refused};
use base_web::response::Failure;
use entities_team::{doing_list as list, doing_list_item as card};
use guild_core::{
    access::InGuild,
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    network::data_server,
};

/// What the member is about to do.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Doing {
    Reading,
    Writing,
    /// A card, a step, a comment or a link.
    Removing,
    RemovingList,
}

/// What the member may do with the lists.
pub(super) struct ListRights {
    is_admin: bool,
    lists: Rights,
}

impl ListRights {
    /// Refuses a server where the module is off, and what the member may not
    /// do there.
    pub(super) async fn to(db: &ADb, member: &InGuild, doing: Doing) -> Result<Self, Failure> {
        let sections = Sections::of(db, member, LISTS).await?;
        let rights = Self {
            is_admin: member.access.can_manage_settings(),
            lists: sections.rights(LISTS),
        };
        if rights.is_admin {
            return Ok(rights);
        }
        let lists = rights.lists;
        let works = lists.can_moderate || lists.can_configure;
        let may = match doing {
            Doing::Reading => lists.can_view,
            Doing::Writing => works,
            Doing::Removing => works || lists.can_delete,
            Doing::RemovingList => lists.can_delete,
        };
        if may {
            Ok(rights)
        } else if doing == Doing::Reading {
            Err(sections::closed(LISTS))
        } else {
            Err(refused(StatusCode::FORBIDDEN, "api.list_write_closed"))
        }
    }

    /// A comment is removed by who wrote it, or by who may delete here.
    pub(super) fn may_remove_any_comment(&self) -> bool {
        self.is_admin || self.lists.can_delete
    }
}

/// A list the member works on: `data_id` is the server whose data theirs uses,
/// where the lists are kept.
pub(super) struct Board {
    pub(super) rights: ListRights,
    pub(super) data_id: String,
    pub(super) list: list::Model,
}

impl Board {
    pub(super) async fn open(
        db: &ADb,
        member: &InGuild,
        list_id: &str,
        doing: Doing,
    ) -> Result<Self, Failure> {
        let rights = ListRights::to(db, member, doing).await?;
        let data_id = data_server(db, &member.guild_id).await;
        let list = list::Entity::find_by_id(list_id)
            .filter(list::Column::GuildId.eq(data_id.as_str()))
            .one(db)
            .await?
            .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_not_found"))?;
        Ok(Self {
            rights,
            data_id,
            list,
        })
    }

    /// The card `id` of the list.
    pub(super) async fn card<C: ConnectionTrait>(
        &self,
        db: &C,
        id: &str,
    ) -> Result<card::Model, Failure> {
        let card = self.card_named(id).one(db).await?;
        card.ok_or_else(card_not_found)
    }

    /// The identifier of that card, to know that it is there.
    pub(super) async fn card_id(&self, db: &ADb, id: &str) -> Result<String, Failure> {
        let card = self
            .card_named(id)
            .select_only()
            .column(card::Column::Id)
            .into_tuple()
            .one(db)
            .await?;
        card.ok_or_else(card_not_found)
    }

    fn card_named(&self, id: &str) -> Select<card::Entity> {
        card::Entity::find_by_id(id)
            .filter(card::Column::ListId.eq(self.list.id.as_str()))
            .filter(card::Column::GuildId.eq(self.data_id.as_str()))
    }
}

fn card_not_found() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.list_card_not_found")
}
