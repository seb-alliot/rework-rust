use runique::prelude::*;

model! {
    StaffServerLink,
    table: "staff_server_links",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        StaffServerSyncMode as "StaffServerSyncMode": [
            MainToStaff = "MAIN_TO_STAFF",
            StaffToMain = "STAFF_TO_MAIN",
            Bidirectional = "BIDIRECTIONAL",
        ],
    },
    {
        // Le serveur principal (celui qui "possède" le staff)
        main_guild_id: text [required],

        // Le serveur staff dédié
        staff_guild_id: text [required],

        sync_mode: choice [enum(StaffServerSyncMode), default: "MAIN_TO_STAFF"],

        // Hiérarchie staff liée (null = toutes les hiérarchies)
        hierarchy_id: Pk [nullable],

        // Rôle "Staff" générique sur le serveur qui n'a PAS la hiérarchie complète
        // (ex: si MAIN_TO_STAFF, c'est le rôle staff sur le serveur staff)
        simple_staff_role_id: text [nullable],

        // Salon de logs pour les syncs sur le serveur principal
        main_log_channel_id: text [nullable],
        // Salon de logs pour les syncs sur le serveur staff
        staff_log_channel_id: text [nullable],

        // ── Notifications cross-serveur (salons sur le serveur STAFF) ──
        // Miroir des alertes de modération (automod, ghost ping, honeypot)
        modlog_mirror_channel_id: text [nullable],
        // Rapports de sanction créés sur le serveur principal
        sanction_report_channel_id: text [nullable],
        // Rapports internes sur un membre du staff, copiés ici à leur création
        internal_report_channel_id: text [nullable],
        // Alertes de nouvelles candidatures de recrutement
        recruitment_alert_channel_id: text [nullable],
        // Si true, les salons d'entretien de recrutement sont créés sur le serveur staff
        recruitment_on_staff_server: bool [default: false],
        // Si true, le serveur staff a son propre planning, recrutement, etc. : le dashboard
        // ne bascule plus sur le principal pour les pages Équipe
        separate_staff_pages: bool [default: false],
        // Catégorie (staff) pour les salons d'entretien
        staff_recruitment_category_id: text [nullable],
        // Onboarding : invitation automatique au serveur staff au premier rôle staff
        onboarding_invite_enabled: bool [default: false],
        // Salon (staff) depuis lequel créer l'invitation (fallback: rules/system channel)
        onboarding_invite_channel_id: text [nullable],
        // Salon (staff) recevant l'alerte de départ du staff (avec bouton kick)
        offboarding_alert_channel_id: text [nullable],

        enabled: bool [default: true],

        created_by_user_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via main_guild_id [cascade, cascade] as "staff_server_links_mainGuildId_fkey",
        belongs_to: Guild via staff_guild_id [cascade, cascade] as "staff_server_links_staffGuildId_fkey",
        belongs_to: StaffHierarchy via hierarchy_id [set_null, cascade] as "staff_server_links_hierarchyId_fkey",
        has_many: StaffServerRoleMapping via link_id as role_mappings,
    },
    meta: {
        unique_together: [
            (main_guild_id, staff_guild_id, hierarchy_id) as "staff_server_links_mainGuildId_staffGuildId_hierarchyId_key",
        ],
        indexes: [
            (main_guild_id) as "staff_server_links_mainGuildId_idx",
            (staff_guild_id) as "staff_server_links_staffGuildId_idx",
            (enabled) as "staff_server_links_enabled_idx",
        ],
    },
}
