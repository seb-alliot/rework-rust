use runique::prelude::*;

// Nombre de déclenchements d'un workflow pour un membre sur la période en
// cours, lu par les conditions « au plus N fois aujourd'hui / cette heure ».
// Une ligne par période : elle est remise à un quand la période change, ce
// qui borne la table sans balayage de nettoyage.
model! {
    WorkflowMemberRun,
    table: "workflow_member_runs",
    columns: camelCase,
    pk: (workflow_id, user_id, period),
    {
        workflow_id: Pk [required],
        user_id: text [required],
        // `day` ou `hour`
        period: text [required],
        // Jour (AAAA-MM-JJ) ou heure (AAAA-MM-JJTHH) dans le fuseau du serveur
        period_key: text [required],
        count: int [default: 0],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade, cascade] as "workflow_member_runs_workflowId_fkey",
    },
}
