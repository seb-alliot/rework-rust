//! Where the emojis and the stickers used on the servers come from
//! (`assetSourceService.ts`). A message only has their number: the servers of the bot are
//! known, and Discord is asked for the others, once each and little by little.
mod breaker;
mod noted;
mod official_stickers;
mod resolving;
pub mod servers;

pub use self::{
    noted::{Kind, Sighting, note, write_noted},
    official_stickers::is_official,
    resolving::resolve_some,
};
