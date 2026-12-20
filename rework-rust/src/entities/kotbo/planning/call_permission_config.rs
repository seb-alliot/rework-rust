use runique::prelude::*;

// Contrôle qui peut planifier des appels depuis le Planning: tout le monde, ou une liste de rôles/membres Discord précise.
model! {
    CallPermissionConfig,
    table: "call_permission_configs",
    pk: id => Pk,
    enums: {
        CallPermissionMode: [
            Everyone = "EVERYONE",
            Restricted = "RESTRICTED",
        ],
    },
    {
        guild_id: text [required, unique],
        mode: choice [enum(CallPermissionMode), default: "EVERYONE"],
        allowed_role_ids: json [default: "[]"],
        allowed_user_ids: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
}
