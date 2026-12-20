use runique::prelude::*;

// Rôle donné pour une durée par l'action « Donner un rôle temporaire ».
// Un balayage à la minute retire le rôle à l'échéance puis efface la ligne.
model! {
    WorkflowTemporaryRole,
    table: "workflow_temporary_roles",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        role_id: text [required],
        expires_at: timestamp_tz [required],
        // Retraits refusés par Discord pour une raison passagère ; la ligne est
        // abandonnée au-delà d'un plafond pour ne pas réessayer indéfiniment.
        attempts: int [default: 0],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, role_id)],
        indexes: [(expires_at)],
    },
}
