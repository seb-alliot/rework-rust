use runique::prelude::*;

// Rôle donné pour une durée par l'action « Donner un rôle temporaire ».
// Un balayage à la minute retire le rôle à l'échéance puis efface la ligne.
model! {
    WorkflowTemporaryRole,
    table: "workflow_temporary_roles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        role_id: text [required],
        expires_at: timestamp [required],
        // Retraits refusés par Discord pour une raison passagère ; la ligne est
        // abandonnée au-delà d'un plafond pour ne pas réessayer indéfiniment.
        attempts: int [default: 0],
        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "workflow_temporary_roles_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id, role_id) as "workflow_temporary_roles_guildId_userId_roleId_key",
        ],
        indexes: [
            (expires_at) as "workflow_temporary_roles_expiresAt_idx",
        ],
    },
}
