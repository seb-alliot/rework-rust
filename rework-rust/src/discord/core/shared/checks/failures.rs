//! Why a command failed, and what its member is told of it
//! (`apps/bot/src/utils/failureKind.ts`).
use std::fmt;

use runique::{prelude::DbErr, sea_orm::SqlErr};

use base_discord::{DiscordError, Refusal};
use base_web::response::Failure;

#[derive(Debug)]
pub enum Failed {
    Discord(Refusal),
    Database(DbErr),
    /// Nothing could be sent, for this reason: a channel gone, a member who takes nothing.
    Undelivered(&'static str),
}

impl Failed {
    /// Whether the interaction closed meanwhile: the member left, or Discord waited more
    /// than three seconds. Nobody is there to be told.
    pub fn is_expired(&self) -> bool {
        const UNKNOWN_INTERACTION: u32 = 10062;
        matches!(self, Self::Discord(refusal) if refusal.code == Some(UNKNOWN_INTERACTION))
    }

    /// What the member is told.
    pub fn told(&self) -> &'static str {
        match self {
            Self::Discord(refusal) => told_of_discord(refusal),
            Self::Database(error) => told_of_database(error),
            Self::Undelivered(_) => UNEXPECTED,
        }
    }

    /// What the member is told, in the words of `usual` when nothing precise can be said.
    pub fn told_or(&self, usual: impl FnOnce() -> String) -> String {
        match self.told() {
            UNEXPECTED => usual(),
            told => told.to_string(),
        }
    }
}

const UNEXPECTED: &str = "Une erreur est survenue. L'incident a ete signale.";

fn told_of_discord(refusal: &Refusal) -> &'static str {
    match refusal.code {
        Some(50035) => {
            return "Le message envoye a Discord a ete refuse : un champ depasse la taille permise ou est vide.";
        }
        Some(50001 | 50013 | 50021 | 50025) => {
            return "Le bot n'a pas les permissions Discord necessaires pour cette action.";
        }
        Some(10003 | 10004 | 10007 | 10008 | 10011 | 10013 | 10015 | 10026 | 10062) => {
            return "La ressource Discord visee n'existe plus.";
        }
        _ => {}
    }
    match refusal.error {
        DiscordError::Unavailable(_) => {
            "Discord est momentanement indisponible. Reessayez dans quelques instants."
        }
        DiscordError::Refused(_) => UNEXPECTED,
    }
}

fn told_of_database(error: &DbErr) -> &'static str {
    match error.sql_err() {
        Some(SqlErr::UniqueConstraintViolation(_)) => return "Cet element existe deja.",
        Some(SqlErr::ForeignKeyConstraintViolation(_)) => {
            return "Cet element est encore utilise ailleurs et ne peut pas etre modifie ainsi.";
        }
        _ => {}
    }
    match error {
        DbErr::Conn(_) => "Base de donnees injoignable. Reessayez dans quelques instants.",
        DbErr::ConnectionAcquire(_) => {
            "La base de donnees met trop de temps a repondre. Reessayez dans quelques instants."
        }
        DbErr::RecordNotFound(_) | DbErr::RecordNotUpdated => "Cet element n'existe plus.",
        _ => UNEXPECTED,
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discord(refusal) => write!(f, "Discord : {}", refusal.in_full()),
            Self::Database(error) => write!(f, "base : {error}"),
            Self::Undelivered(reason) => f.write_str(reason),
        }
    }
}

impl From<Refusal> for Failed {
    fn from(refusal: Refusal) -> Self {
        Self::Discord(refusal)
    }
}

impl From<DbErr> for Failed {
    fn from(error: DbErr) -> Self {
        Self::Database(error)
    }
}

impl From<DiscordError> for Failed {
    fn from(error: DiscordError) -> Self {
        Refusal::from(error).into()
    }
}

impl From<Failure> for Failed {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Db(error) => error.into(),
            Failure::Discord(error) => error.into(),
            // A server the database doesn't know: nothing the member can do.
            Failure::Refused(status, why) => DbErr::Custom(format!("{status} : {why}")).into(),
        }
    }
}
