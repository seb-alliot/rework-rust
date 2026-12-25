use runique::prelude::*;

// Journal d'exécution d'un prunage : qui, quand, sur quels critères, et la
// liste exacte des membres expulsés. Conservé pour audit a posteriori.
model! {
    GhostPruneRun,
    table: "ghost_prune_runs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        executed_by_id: text [required],
        executed_by_name: text [required],

        // RUNNING | COMPLETED | PARTIAL | FAILED
        status: text [default: "RUNNING"],

        // Statut d'activité visé par le run (INACTIVE, SPECTATOR…)
        target_statuses: array(text) [nullable, default: []],

        total_targeted: int [default: 0],
        success_count: int [default: 0],
        failure_count: int [default: 0],

        // Liste complète des membres effectivement expulsés
        kicked_user_ids: array(text) [nullable, default: []],
        // [{ userId, username, error }] pour les échecs (permissions, membre parti…)
        failures: json_binary [nullable],

        reason: text [nullable],
        // Snapshot de GhostAnalyzerConfig au moment du run, pour comprendre plus tard
        // sur quels seuils la décision a été prise.
        criteria: json_binary [nullable],

        started_at: timestamp [auto_now],
        completed_at: timestamp [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ghost_prune_runs_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, started_at) as "ghost_prune_runs_guildId_startedAt_idx",
        ],
    },
}
