//! The export of another bot: the channels and the roles the bot found in it
//! (`POST /migration/found`), then the settings they are given to
//! (`POST /migration/assign`).
use runique::{
    forms::fields::BinaryField,
    prelude::{
        serde_json::{self, Value},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base_writing::format::discord_id_in;
use entities_servers::guild;
use form_shared::refuse_saying;

/// The settings an export may fill: the bot's name, its column there and here,
/// and the text.
pub const SETTINGS: [(&str, &str, guild::Column, &str); 6] = [
    (
        "ticketCategory",
        "ticketCategoryId",
        guild::Column::TicketCategoryId,
        "mig_set_ticket_category",
    ),
    (
        "ticketLogChannel",
        "ticketLogChannelId",
        guild::Column::TicketLogChannelId,
        "mig_set_ticket_logs",
    ),
    (
        "welcomeChannel",
        "publicChannelId",
        guild::Column::PublicChannelId,
        "mig_set_welcome",
    ),
    (
        "logChannel",
        "logChannelId",
        guild::Column::LogChannelId,
        "mig_set_logs",
    ),
    (
        "suggestionChannel",
        "digestChannelId",
        guild::Column::DigestChannelId,
        "mig_set_suggestions",
    ),
    (
        "moderatorRole",
        "moderatorRoleId",
        guild::Column::ModeratorRoleId,
        "mig_set_mod_role",
    ),
];

/// A channel or a role of the server the export names.
#[derive(Serialize)]
pub struct FoundId {
    pub path: String,
    pub value: String,
    /// `channel` or `role`.
    pub kind: &'static str,
    pub name: String,
}

/// The file another bot exported. It isn't kept: the bot looks for ids in it.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BotExport {
    pub form: Forms,
}

const EXPORT: &str = "export";

impl BotExport {
    pub const NAME: &'static str = "bot_export";

    /// `None` when the file isn't JSON.
    pub fn content(&self) -> Option<Value> {
        let file = self.cleaned::<Vec<u8>>(EXPORT)?;
        let file = String::from_utf8_lossy(&file);
        serde_json::from_str(file.trim_start_matches('\u{feff}')).ok()
    }
}

impl FormAccess for BotExport {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, which sends it as soon as it is picked. No size limit
        // of its own, as in the bot: only `RUNIQUE_MAX_UPLOAD_MB` applies.
        form.field(&BinaryField::new(EXPORT).required());
    }
}

impl RuniqueForm for BotExport {}

/// Each once: a channel quoted ten times isn't worth ten lines.
pub fn each_once(mut found: Vec<FoundId>) -> Vec<FoundId> {
    let mut seen = HashSet::new();
    found.retain(|one| seen.insert(one.value.clone()));
    found
}

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct Assignments {
    pub form: Forms,
}

/// `welcomeChannel:123`, one for each setting picked.
const PICKED: &str = "assignments";

impl Assignments {
    pub const NAME: &'static str = "assignments_of_ids";

    /// The settings to fill, as the bot names their columns. Of two ids given to
    /// the same one, the last is kept.
    fn picked(&self) -> Vec<(&'static str, guild::Column, String)> {
        let sent = self.cleaned_enums::<String>(PICKED);
        SETTINGS
            .iter()
            .filter_map(|(setting, name, column, _)| {
                let id = sent.iter().rev().find_map(|one| {
                    let (picked, id) = one.split_once(':')?;
                    (picked == *setting).then(|| discord_id_in(id)).flatten()
                })?;
                Some((*name, *column, id))
            })
            .collect()
    }

    /// Writes them, and answers the names of what was filled.
    pub async fn write(&self, db: &ADb, guild_id: &str) -> Result<Vec<&'static str>, DbErr> {
        fill_settings(db, guild_id, self.picked()).await
    }
}

/// Gives each setting its identifier: its name for the bot, its column and the
/// identifier. Answers the names.
pub async fn fill_settings(
    db: &ADb,
    guild_id: &str,
    picked: Vec<(&'static str, guild::Column, String)>,
) -> Result<Vec<&'static str>, DbErr> {
    let mut row = guild::ActiveModel {
        updated_at: Set(base_database::db::now()),
        ..Default::default()
    };
    for (_, column, id) in &picked {
        row.set(*column, id.as_str().into());
    }
    guild::Entity::update_many()
        .set(row)
        .filter(guild::Column::Id.eq(guild_id))
        .exec(db)
        .await?;
    Ok(picked.into_iter().map(|(name, ..)| name).collect())
}

impl FormAccess for Assignments {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, a list beside each id.
        form.field(&HiddenField::new(PICKED));
    }
}

#[async_trait]
impl RuniqueForm for Assignments {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != PICKED || !self.picked().is_empty() {
            return true;
        }
        let why = t("dashboard.mig_match_failed").into_owned();
        refuse_saying(self.forms_mut(), name, why)
    }
}
