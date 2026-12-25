use runique::prelude::*;

model! {
    AdminPermissionRequest,
    table: "admin_permission_requests",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        AdminPermissionRequestType as "AdminPermissionRequestType": [
            RoleCreate = "ROLE_CREATE",
            RolePermissionEdit = "ROLE_PERMISSION_EDIT",
            MemberRoleGrant = "MEMBER_ROLE_GRANT",
        ],
        AdminPermissionRequestStatus as "AdminPermissionRequestStatus": [
            Pending = "PENDING",
            Approved = "APPROVED",
            Rejected = "REJECTED",
            Expired = "EXPIRED",
        ],
    },
    {
        guild_id: text [required],

        kind: choice [enum(AdminPermissionRequestType), required, column: "type"],
        status: choice [enum(AdminPermissionRequestStatus), default: "PENDING"],

        // Cible de la demande (selon type)
        target_role_id: text [nullable],
        target_role_name: text [nullable],
        target_member_id: text [nullable],

        // Bitfield demandé, sérialisé en string (bigint), et payload complet pour
        // une création de rôle (appliqué seulement si la demande est approuvée)
        requested_permission_bits: text [required],
        pending_role_create_payload: json_binary [nullable],

        requested_by_user_id: text [required],
        requested_by_tag: text [nullable],
        // SLASH_COMMAND | MCP | DASHBOARD
        requested_via: text [required],
        request_reason: text [nullable],

        // Message embed posté dans le salon staff
        staff_channel_id: text [nullable],
        staff_message_id: text [nullable],

        // Décision
        decided_by_user_id: text [nullable],
        decided_by_tag: text [nullable],
        decision_reason: text [nullable],
        decided_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "admin_permission_requests_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, status) as "admin_permission_requests_guildId_status_idx",
        ],
    },
}
