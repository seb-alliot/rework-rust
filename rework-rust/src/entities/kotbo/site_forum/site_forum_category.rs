use runique::prelude::*;

model! {
    SiteForumCategory,
    table: "site_forum_categories",
    pk: id => Pk,
    enums: {
        SiteForumMode: [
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
        write_role_ids: json [default: "[]"],
        // Seul le staff ouvre des sujets (annonces, règles) ; les membres répondent.
        staff_topics_only: bool [default: false],
        sort_order: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade],
        has_many: SiteForumTopic via category_id as topics,
    },
    meta: {
        unique_together: [(site_id, slug)],
        indexes: [
            (guild_id),
            (channel_id),
        ],
    },
}
