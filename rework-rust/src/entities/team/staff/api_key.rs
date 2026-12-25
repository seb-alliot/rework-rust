use runique::prelude::*;

model! {
    APIKey,
    table: "api_keys",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        created_by_user_id: Pk [required],
        // SHA256 du vrai clé
        key_hash: text [required, unique],
        // Les premiers/derniers 8 chars pour affichage (format: aab...xyz)
        display_key: text [required, unique],

        name: text [default: "Mon clé API"],
        // permissions supportées
        permissions: array(text) [nullable, default: []],
        is_active: bool [default: true],
        last_used_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via created_by_user_id [cascade, cascade] as "api_keys_createdByUserId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, created_by_user_id) as "api_keys_guildId_createdByUserId_idx",
        ],
    },
}
