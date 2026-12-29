//! The sanctions a tag costs, given by the bot itself.
use runique::prelude::*;

use super::{
    applied::{Deciding, Outcome, Worn},
    decision::Hit,
};
use base_discord::server_content::server::Member;
use base_web::response::Failure;
use guild_moderation::applied_sanctions::{
    Person, Source,
    by_filter::{Chosen, give},
};

impl Deciding<'_> {
    pub async fn sanction(
        &self,
        member: &Member,
        worn: &Worn<'_>,
        hit: &Hit,
    ) -> Result<Outcome, Failure> {
        let chosen = Chosen {
            action: hit.action,
            duration_min: hit.duration_min,
            source: Source::TagAutomod,
        };
        let target = Person::from(member);
        let whom = (&target, Some(member));
        let reason = self.reason(worn, hit);
        let given = give(&self.engine.db, self.server.id(), whom, chosen, &reason).await?;
        Ok(if given.is_some() {
            Outcome::Applied
        } else {
            Outcome::Failed
        })
    }
}
