use runique::prelude::*;

model! {
    McpApiKey,
    table: "mcp_api_keys",
    pk: id => Pk,
    {
        guild_id: text [required],

        name: text [required],
        key_hash: text [required, unique],
        display_key: text [required],
        // Liste de McpKeyPermission : READ_STATS, READ_MEMBERS, READ_SANCTIONS, READ_STAFF, READ_TICKETS, READ_COMMUNITY, READ_ECONOMY, READ_MODERATION, READ_ANALYTICS, WRITE_SANCTIONS, WRITE_MESSAGES, WRITE_TICKETS, WRITE_COMMUNITY, WRITE_MEMBERS, READ_WORKFLOWS, WRITE_WORKFLOWS, READ_SITE, WRITE_SITE.
        permissions: json [default: "[]"],
        is_active: bool [default: true],
        last_used_at: timestamp_tz [nullable],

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

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: McpKeyFeatureAccess via key_id as feature_access,
    },
    meta: {
        indexes: [(guild_id, is_active)],
    },
}
