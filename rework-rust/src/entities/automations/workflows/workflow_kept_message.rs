use runique::prelude::*;

// Message publié par une étape « Tenir un message à jour », modifié ensuite
// à chaque passage au lieu d'en publier un nouveau.
model! {
    WorkflowKeptMessage,
    table: "workflow_kept_messages",
    columns: camelCase,
    pk: (workflow_id, node_id),
    {
        workflow_id: Pk [required],
        node_id: text [required],
        channel_id: text [required],
        message_id: text [required],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade, cascade] as "workflow_kept_messages_workflowId_fkey",
    },
}
