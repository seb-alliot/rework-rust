//! Who finished a dungeon first, told to the server.
use crate::fights::prize::Announced;
use guild_adventures::dungeons::clear::FirstClear;

impl Announced for FirstClear<'_> {
    const TEXTS: (&'static str, &'static str, &'static str) = (
        "rpg_dungeon_first_clear_announce_title",
        "rpg_dungeon_first_clear_announce_desc",
        "dungeon",
    );

    fn shown_name(&self) -> String {
        format!("{} {}", self.dungeon.emoji, self.dungeon.name)
    }

    fn is_rare(&self) -> bool {
        true
    }
}
