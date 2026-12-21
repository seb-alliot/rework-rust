use runique::prelude::*;

model! {
    CommunitySite,
    table: "community_sites",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required, unique],
        // Segment d'URL : /s/<slug>. Minuscules, chiffres et tirets.
        slug: text [required, unique],
        published: bool [default: false],

        // Surcharges du branding Discord. Nul = repris du serveur.
        name: text [nullable],
        tagline: text [nullable],
        logo_url: text [nullable],
        banner_url: text [nullable],
        favicon_url: text [nullable],

        // Thème prêt à l'emploi et ses réglages (accent, police, arrondis, fond,
        // disposition de la navigation). Le CSS libre est stocké déjà filtré.
        theme: text [default: "azur"],
        theme_settings: json_binary [default: "{}"],
        custom_css: text [nullable],

        // Menu : [{ label, pageId | href | module, children: [...] }].
        navigation: json_binary [default: "[]"],
        home_page_id: text [nullable],

        // Fiche équipe : hiérarchies montrées, champs affichés (bio, absence,
        // ancienneté, statistiques).
        staff_page: json_binary [default: "{}"],
        // Widgets, partenaires saisis à la main, commentaires par défaut…
        settings: json_binary [default: "{}"],
        // Récompenses de l'activité sur le site (visite du jour, participation,
        // lecture, vote) : montants en monnaie du bot et en XP, plafonds.
        rewards: json_binary [default: "{}"],

        wiki_editor_role_ids: array(text) [nullable, default: []],
        blog_editor_role_ids: array(text) [nullable, default: []],
        wiki_announce_channel_id: text [nullable],
        blog_announce_channel_id: text [nullable],

        // Suspension par l'administration Kotbo : le site répond 451 et ne peut
        // plus être republié par le serveur tant qu'elle n'est pas levée.
        suspended_at: timestamp [nullable],
        suspended_reason: text [nullable],
        suspended_by_id: text [nullable],

        created_by_id: text [required],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "community_sites_guildId_fkey",
        has_many: SiteForumCategory via site_id as forum_categories,
        has_many: SiteSlugRedirect via site_id as redirects,
        has_many: SitePage via site_id as pages,
        has_many: SiteAsset via site_id as assets,
        has_many: SiteReport via site_id as reports,
        has_many: SiteVoteSite via site_id as vote_sites,
    },
    meta: {
        indexes: [
            (published) as "community_sites_published_idx",
        ],
    },
}
