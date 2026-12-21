use runique::prelude::*;

model! {
    SiteForumCategory,
    table: "site_forum_categories",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SiteForumMode as "SiteForumMode": [
            Site = "SITE",
            Mirror = "MIRROR",
        ],
    },
    {
        site_id: Pk [required],
        guild_id: text [required],

        name: text [required],
        slug: text [required],
        description: text [default: ""],
        mode: choice [enum(SiteForumMode), default: "SITE"],
        // MIRROR : salon forum Discord recopié, et webhook qui y publie au nom des membres.
        channel_id: text [nullable],
        webhook_id: text [nullable],
        // Jeton du webhook, chiffré (secretBox).
        webhook_token: text [nullable],
        // Rôles autorisés à écrire ; vide = tous les membres. Le staff écrit toujours.
        write_role_ids: array(text) [nullable, default: []],
        // Seul le staff ouvre des sujets (annonces, règles) ; les membres répondent.
        staff_topics_only: bool [default: false],
        sort_order: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade, cascade] as "site_forum_categories_siteId_fkey",
        has_many: SiteForumTopic via category_id as topics,
    },
    meta: {
        unique_together: [
            (site_id, slug) as "site_forum_categories_slug_key",
        ],
        indexes: [
            (guild_id) as "site_forum_categories_guildId_idx",
            (channel_id) as "site_forum_categories_channelId_idx",
        ],
    },
}
