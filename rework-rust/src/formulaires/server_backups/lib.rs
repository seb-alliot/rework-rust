//! The copies of a server: `/dashboard/{guild_id}/backups`. Written by hand: the
//! bot, which reads the server on Discord, makes them.
mod imported_backup;
mod new_backup;

pub use imported_backup::ImportedBackup;
pub use new_backup::{LONGEST_NAME, MESSAGES, NewBackup, PARTS};
