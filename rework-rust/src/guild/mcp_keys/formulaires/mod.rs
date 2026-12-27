//! The keys and the tone of a server's AI connection:
//! `/dashboard/{guild_id}/mcp-settings`.
mod new_key;
mod server_tone;

pub use new_key::NewKey;
pub use server_tone::ServerTone;
