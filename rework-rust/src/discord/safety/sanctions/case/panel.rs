//! One section of a case, ready to be shown.
// Bot: memberCaseService.ts, `buildMemberCasePanel`.
use runique::prelude::{ADb, DbErr};

use super::{Section, account, activity, read::Case, sanctions, summary};
use crate::ink::Ink;
use base_discord::requests::messages::Message;
use discord_shared::sending::calls::Call;

/// What a panel is about.
#[derive(Clone, Copy)]
pub struct Asked<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub section: Section,
    /// Of the sanctions, from 0.
    pub page: u64,
}

impl<'a> Asked<'a> {
    pub fn summary(guild_id: &'a str, user_id: &'a str) -> Self {
        Self {
            guild_id,
            user_id,
            section: Section::Summary,
            page: 0,
        }
    }

    pub async fn drawn(self, call: &Call) -> Result<Message, DbErr> {
        let page = if self.section == Section::Sanctions {
            self.page
        } else {
            0
        };
        let db: &ADb = &call.engine.db;
        let ink = Ink::of(call.lang).await;
        let case = Case::read(db, self.guild_id, self.user_id, page, ink).await?;
        let (panel, picture) = match self.section {
            Section::Summary => (summary::drawn(&case), None),
            Section::Sanctions => (sanctions::drawn(&case), None),
            Section::Account => (account::drawn(&case), None),
            Section::Activity => activity::drawn(db, &case).await,
        };
        Ok(Message {
            files: picture.into_iter().collect(),
            // The picture of the section shown before.
            kept_files: Some(Vec::new()),
            ..Message::components(vec![panel])
        })
    }
}
