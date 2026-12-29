use runique::prelude::*;

model! {
    SitePage,
    table: "site_pages",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        SitePageKind as "SitePageKind": [
            Page = "PAGE",
            Wiki = "WIKI",
            Blog = "BLOG",
        ],
        SiteVisibility as "SiteVisibility": [
            Public = "PUBLIC",
            Members = "MEMBERS",
            Roles = "ROLES",
            Staff = "STAFF",
        ],
    },
    {
        site_id: Pk [required],
        guild_id: text [required],
        kind: choice [enum(SitePageKind), default: "PAGE"],
        slug: text [required],
        title: text [required],
        // Résumé (listes d'articles, Open Graph) et couverture.
        excerpt: text [nullable],
        cover_url: text [nullable],
        icon: text [nullable],

        // Arborescence du wiki. Nul = racine.
        parent_id: Pk [nullable],
        sort_order: int [default: 0],
        tags: array(text) [nullable, default: []],

        visibility: choice [enum(SiteVisibility), default: "PUBLIC"],
        visible_role_ids: array(text) [nullable, default: []],

        // Brouillon : le document en cours d'édition, et l'état Yjs qui le porte
        // pendant l'édition à plusieurs.
        draft_content: json_binary [default: "{\"type\":\"doc\",\"content\":[]}"],
        collab_state: blob [nullable],
        has_unpublished_changes: bool [default: true],

        // Version vue par le public. Nul tant que la page n'a jamais été publiée.
        published_content: json_binary [nullable],
        published_title: text [nullable],
        published_at: timestamp [nullable],
        first_published_at: timestamp [nullable],
        // Publication programmée du brouillon.
        scheduled_at: timestamp [nullable],
        archived_at: timestamp [nullable],

        comments_enabled: bool [default: true],
        seo_title: text [nullable],
        seo_description: text [nullable],

        // Texte brut de la version publiée, sans accents et en minuscules : la
        // recherche plein texte porte sur un index GIN posé par la migration.
        search_text: text [default: ""],

        author_id: text [required],
        last_edited_by_id: text [nullable],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade, cascade] as "site_pages_siteId_fkey",
        belongs_to: SitePage via parent_id [set_null, cascade] as "site_pages_parentId_fkey",
        has_many: SiteAutoPost via page_id as auto_posts,
        has_many: SitePage via parent_id as children,
        has_many: SitePageRevision via page_id as revisions,
        has_many: SiteComment via page_id as comments,
    },
    meta: {
        unique_together: [
            (site_id, kind, slug) as "site_pages_siteId_kind_slug_key",
        ],
        indexes: [
            (site_id, kind, parent_id, sort_order) as "site_pages_siteId_kind_parentId_sortOrder_idx",
            (site_id, kind, published_at) as "site_pages_siteId_kind_publishedAt_idx",
            (scheduled_at) as "site_pages_scheduledAt_idx",
            (search_text) using full_text("simple") as "site_pages_search_idx",
        ],
    },
}
