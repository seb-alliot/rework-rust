use runique::prelude::*;

// Knowledge base article: posted by the staff with /kb, and suggested to the
// member by its keywords before a ticket is opened.
model! {
    TicketKbArticle,
    table: "ticket_kb_articles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        title: text [required],
        category: text [nullable],
        // Shown as is (Discord Markdown), without variables
        content: text [required],
        // Words that make the article suggested
        keywords: array(text) [default: []],
        // Ticket types concerned. Empty = all
        ticket_type_ids: array(text) [default: []],
        enabled: bool [default: true],
        position: int [default: 0],

        // Suggested to a member, found useful by them, posted by the staff
        suggested_count: int [default: 0],
        resolved_count: int [default: 0],
        posted_count: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ticket_kb_articles_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, enabled) as "ticket_kb_articles_guildId_enabled_idx",
            (guild_id, position) as "ticket_kb_articles_guildId_position_idx",
        ],
    },
}
