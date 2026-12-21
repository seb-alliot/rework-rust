use runique::prelude::*;

// Contrôle qui peut planifier des appels depuis le Planning: tout le monde, ou une liste de rôles/membres Discord précise.
model! {
    CallPermissionConfig,
    table: "call_permission_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    enums: {
        CallPermissionMode as "CallPermissionMode": [
            Everyone = "EVERYONE",
            Restricted = "RESTRICTED",
        ],
    },
    {
        mode: choice [enum(CallPermissionMode), default: "EVERYONE"],
        allowed_role_ids: array(text) [nullable, default: []],
        allowed_user_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "call_permission_configs_guildId_fkey",
    },
}
