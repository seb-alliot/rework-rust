use runique::prelude::*;

// Droits d'une cle sur un module, comme `DashboardFeatureRoleAccess` pour un role.
//
// Une cle sans aucune ligne garde ses permissions globales partout (cles
// existantes comprises). Des la premiere ligne, elle est en liste blanche :
// les outils d'un module sans ligne sont refuses.
model! {
    McpKeyFeatureAccess,
    table: "mcp_key_feature_accesses",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        key_id: Pk [required],
        feature_key: text [required],

        can_view: bool [default: false],
        can_moderate: bool [default: false],
        can_configure: bool [default: false],
        can_delete: bool [default: false],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: McpApiKey via key_id [cascade, cascade] as "mcp_key_feature_accesses_keyId_fkey",
    },
    meta: {
        unique_together: [
            (key_id, feature_key) as "mcp_key_feature_accesses_keyId_featureKey_key",
        ],
        indexes: [
            (guild_id, feature_key) as "mcp_key_feature_accesses_guildId_featureKey_idx",
        ],
    },
}
