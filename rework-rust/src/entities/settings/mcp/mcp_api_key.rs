use runique::prelude::*;

model! {
    McpApiKey,
    table: "mcp_api_keys",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        McpKeyPermission as "McpKeyPermission": [
            ReadStats = "READ_STATS",
            ReadMembers = "READ_MEMBERS",
            ReadSanctions = "READ_SANCTIONS",
            ReadStaff = "READ_STAFF",
            ReadTickets = "READ_TICKETS",
            ReadCommunity = "READ_COMMUNITY",
            ReadEconomy = "READ_ECONOMY",
            ReadModeration = "READ_MODERATION",
            ReadAnalytics = "READ_ANALYTICS",
            WriteSanctions = "WRITE_SANCTIONS",
            WriteMessages = "WRITE_MESSAGES",
            WriteTickets = "WRITE_TICKETS",
            WriteCommunity = "WRITE_COMMUNITY",
            WriteMembers = "WRITE_MEMBERS",
            ReadWorkflows = "READ_WORKFLOWS",
            WriteWorkflows = "WRITE_WORKFLOWS",
            ReadSite = "READ_SITE",
            WriteSite = "WRITE_SITE",
        ],
    },
    {
        guild_id: text [required],

        name: text [required],
        key_hash: text [required, unique],
        display_key: text [required],
        // Liste de McpKeyPermission : READ_STATS, READ_MEMBERS, READ_SANCTIONS, READ_STAFF, READ_TICKETS, READ_COMMUNITY, READ_ECONOMY, READ_MODERATION, READ_ANALYTICS, WRITE_SANCTIONS, WRITE_MESSAGES, WRITE_TICKETS, WRITE_COMMUNITY, WRITE_MEMBERS, READ_WORKFLOWS, WRITE_WORKFLOWS, READ_SITE, WRITE_SITE.
        permissions: array(McpKeyPermission) [nullable],
        is_active: bool [default: true],
        last_used_at: timestamp [nullable],

        // Compte Discord au nom duquel la cle agit.
        //
        // Une cle sans proprietaire n'est rattachee a personne : elle survivait au
        // depart de celui qui s'en servait, puisque rien ne reliait ses droits a un
        // compte. Quand il est renseigne, chaque appel verifie que ce compte a
        // toujours acces au dashboard du serveur.
        //
        // Nul sur les cles creees avant ce champ : elles gardent l'ancien
        // comportement plutot que de cesser de fonctionner du jour au lendemain.
        owner_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "mcp_api_keys_guildId_fkey",
        has_many: McpKeyFeatureAccess via key_id as feature_access,
    },
    meta: {
        indexes: [
            (guild_id, is_active) as "mcp_api_keys_guildId_isActive_idx",
        ],
    },
}
