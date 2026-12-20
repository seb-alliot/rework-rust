use runique::prelude::*;

model! {
    APIKey,
    table: "api_keys",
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
        permissions: json [default: "[]"],
        is_active: bool [default: true],
        last_used_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via created_by_user_id [cascade],
    },
    meta: {
        indexes: [(guild_id, created_by_user_id)],
    },
}
