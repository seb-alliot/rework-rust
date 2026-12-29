use runique::prelude::*;

model! {
    DashboardAuditLog,
    table: "dashboard_audit_logs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [nullable],
        user: text [required],
        action: text [required],
        context: text [required],
        module: text [required],
        event_type: text [required],
        details: text [required],
        date_iso: timestamp [auto_now],

        created_at: timestamp [auto_now],

        // L'etat du dashboard lit les journaux en deux passes ("Discord" d'un cote,
        // le reste de l'autre), toujours triees par date. Sans `eventType` dans
        // l'index, Postgres remonte l'historique complet du serveur et filtre ligne a
        // ligne : le cout grandit avec l'age du serveur, pas avec la page affichee.
        // La passe hors « Discord » (`eventType <> 'Discord'`) a son propre index
        // partiel, posé en SQL par la migration 20261128110000 : Prisma ne sait pas
        // les déclarer ici.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dashboard_audit_logs_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, date_iso) as "dashboard_audit_logs_guildId_dateIso_idx",
            (guild_id, event_type, date_iso) as "dashboard_audit_logs_guildId_eventType_dateIso_idx",
            (guild_id, date_iso) where (event_type ne "Discord") as "dashboard_audit_logs_guildId_dateIso_hors_discord_idx",
        ],
    },
}
