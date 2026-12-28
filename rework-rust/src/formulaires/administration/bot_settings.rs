//! `/admin/config` and `/admin/shards`: what the bot says it is doing, and how many
//! shards it runs. The bot's routes (`admin.ts`) hold the limits.
use form_shared::page_form::{
    List,
    Sent::{Number, Words, WordsIfAny},
    page_form,
};

page_form!(
    /// `url`: of a stream only.
    BotStatusSettings,
    "bot_status",
    &[("status", Words), ("intervalSeconds", Number)],
    &[List {
        name: "entries",
        most: 20,
        fields: &[("type", Words), ("text", Words), ("url", WordsIfAny)],
        lists: &[],
    }],
);

page_form!(
    /// `mode`: `auto` or `fixed`, which alone needs a number.
    ShardSettings,
    "shards",
    &[("mode", Words), ("shardCount", Number)],
);
