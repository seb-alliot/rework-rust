//! What the bot keeps of a site to serve it to its visitors.
use runique::prelude::AEngine;

use base_cache::shared_with_bot::{forget_key, forget_server_at_once};

/// Makes the visitors see now what was just written: the menu, the lists of pages and the
/// channels the site announces in.
pub(crate) async fn forget(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    forget_key(engine, &format!("site-auto:announce:{guild_id}")).await;
}

/// The same, and the site found at the address `slug`.
pub(crate) async fn forget_with_address(engine: &AEngine, guild_id: &str, slug: &str) {
    forget(engine, guild_id).await;
    forget_key(engine, &format!("site-slug:{slug}")).await;
}
