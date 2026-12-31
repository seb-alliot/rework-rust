//! What is answered to the dashboard.
use runique::prelude::{
    DbErr,
    serde_json::{Value, json},
};

use base_discord::DiscordError;
use discord_shared::checks::failures::Failed;

use crate::life::of_discord;

/// A change made, or on its way.
pub struct Done {
    status: u16,
    message: &'static str,
}

impl Done {
    const fn with(status: u16, message: &'static str) -> Self {
        Self { status, message }
    }
}

pub const CLOSED: Done = Done::with(200, "Salon fermé avec succès.");
pub const CHANGED: Done = Done::with(200, "Salon mis à jour avec succès.");
pub const RENAMED_LATER: Done = Done::with(
    202,
    "Discord n'a pas confirmé le renommage : un salon ne peut changer de nom que deux fois par tranche de dix minutes. Le nouveau nom s'appliquera peut-être d'ici quelques minutes.",
);
pub const FORMER_ROLE_STAYS: Done = Done::with(
    200,
    "Salon mis à jour, mais la réservation précédente n'a pas pu être levée : l'ancien rôle garde l'accès.",
);

/// Why nothing was changed. The page has a text of its own for each `code`.
pub struct Refused {
    status: u16,
    code: &'static str,
    message: &'static str,
}

impl Refused {
    const fn with(status: u16, code: &'static str, message: &'static str) -> Self {
        Self {
            status,
            code,
            message,
        }
    }
}

pub const NOT_FOUND: Refused = Refused::with(404, "tv_channel_not_found", "Salon introuvable.");
pub const NOT_TEMPORARY: Refused =
    Refused::with(404, "tv_temp_channel_unregistered", "Salon non enregistré.");
pub const NOT_CLOSED: Refused = Refused::with(
    409,
    "tv_discord_delete_refused",
    "Discord a refusé la suppression du salon.",
);
pub const NOT_RENAMED: Refused = Refused::with(
    409,
    "tv_discord_rename_refused",
    "Discord a refusé le renommage du salon.",
);
pub const UNKNOWN_ROLE: Refused = Refused::with(
    400,
    "tv_reservation_role_invalid",
    "Rôle de réservation invalide",
);
pub const ROLE_REFUSED: Refused = Refused::with(
    409,
    "tv_reservation_category_refused",
    "La catégorie du salon refuse l'accès à ce rôle",
);

pub enum Stopped {
    Refused(Refused),
    Failed(Failed),
}

impl From<Refused> for Stopped {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

impl From<Failed> for Stopped {
    fn from(failure: Failed) -> Self {
        Self::Failed(failure)
    }
}

impl From<DiscordError> for Stopped {
    fn from(error: DiscordError) -> Self {
        Self::Failed(of_discord(error))
    }
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Failed(error.into())
    }
}

pub fn answered(outcome: Result<Done, Stopped>) -> Result<Value, Failed> {
    match outcome {
        Ok(Done { status, message }) => Ok(json!({ "status": status, "message": message })),
        Err(Stopped::Refused(refused)) => Ok(json!({
            "status": refused.status,
            "code": refused.code,
            "message": refused.message,
        })),
        Err(Stopped::Failed(failure)) => Err(failure),
    }
}
