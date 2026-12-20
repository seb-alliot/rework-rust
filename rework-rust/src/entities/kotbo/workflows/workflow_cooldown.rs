use runique::prelude::*;

// Délai de récupération en cours, posé par un nœud « Délai de récupération ».
// Une ligne par nœud et par titulaire (membre, salon, ou serveur pour une clé
// vide) ; `until` est l'échéance. Une ligne échue est réutilisée au passage
// suivant, et le balayage de nettoyage efface celles qui ne servent plus.
model! {
    WorkflowCooldown,
    table: "workflow_cooldowns",
    pk: id => Pk,
    {
        workflow_id: Pk [required],
        node_id: text [required],
        // `member:<id>`, `channel:<id>`, ou vide pour tout le serveur
        subject_key: text [required],
        until: timestamp_tz [required],
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade],
    },
    meta: {
        unique_together: [(workflow_id, node_id, subject_key)],
        indexes: [(until)],
    },
}
