use runique::prelude::*;

// Variable numérique d'un serveur, partagée entre toutes ses automatisations.
// Tenue pour un membre (`subjectKey` = son identifiant) ou pour tout le
// serveur (`subjectKey` vide).
model! {
    WorkflowVariable,
    table: "workflow_variables",
    columns: camelCase,
    pk: (guild_id, name, subject_key),
    {
        guild_id: text [required],
        name: text [required],
        subject_key: text [required],
        value: float [default: 0],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "workflow_variables_guildId_fkey",
    },
}
