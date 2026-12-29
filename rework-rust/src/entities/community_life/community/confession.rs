use runique::prelude::*;

// ============================================================================
// CONFESSIONS ANONYMES
// ============================================================================
// Le message publié ne porte aucun nom. `authorId` reste en base pour qu'un
// administrateur puisse révéler l'auteur en cas d'abus : chaque révélation est
// gardée dans `ConfessionReveal`. Une confession retirée garde sa ligne : le
// message Discord disparaît, la trace et l'auteur restent.
model! {
    Confession,
    table: "confessions",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ConfessionStatus as "ConfessionStatus": [
            Pending = "PENDING",
            Published = "PUBLISHED",
            Rejected = "REJECTED",
        ],
    },
    {
        guild_id: text [required],
        // Numéro affiché (« Confession #12 »), propre à chaque serveur.
        number: int [required],
        author_id: text [required],
        content: text [required],
        // Salon de publication : il peut changer ensuite, le retrait vise celui-ci.
        channel_id: text [nullable],
        message_id: text [nullable],
        status: choice [enum(ConfessionStatus), default: "PUBLISHED"],
        replies_open: bool [default: true],
        // The text is folded, as its author asked.
        sensitive: bool [default: false],
        // The form said that the staff would see the name.
        author_notified: bool [default: false],
        // The author wants a private message when someone answers.
        notify_replies: bool [default: false],
        reply_notified_at: timestamp [nullable],
        revealed_at: timestamp [nullable],
        revealed_by: text [nullable],
        deleted_at: timestamp [nullable],
        deleted_by: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "confessions_guildId_fkey",
        has_many: ConfessionReply via confession_id as replies,
        has_many: ConfessionReveal via confession_id as reveals,
        has_many: ConfessionReport via confession_id as reports,
    },
    meta: {
        unique_together: [
            (guild_id, number) as "confessions_guildId_number_key",
        ],
        indexes: [
            (guild_id, author_id, created_at) as "confessions_guildId_authorId_createdAt_idx",
        ],
    },
}
