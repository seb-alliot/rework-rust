use runique::prelude::*;

// Liste blanche des instances externes (self-host) autorisees a tourner. Table
// distincte de bot_instance_stats : celle-ci est purgee apres 48 h sans ping,
// alors qu'une autorisation doit survivre. Sans ligne active ici, le master
// refuse de delivrer un bail quand KOTBO_REQUIRE_INSTANCE_AUTH=true.
model! {
    AuthorizedInstance,
    table: "authorized_instances",
    columns: camelCase,
    pk: bot_client_id => Pk,
    {
        label: text [nullable],
        authorized_by: text [required],
        created_at: timestamp [auto_now],
        revoked_at: timestamp [nullable],
        revoked_by: text [nullable],
    },
    meta: {
        indexes: [
            (revoked_at) as "authorized_instances_revokedAt_idx",
        ],
    },
}
