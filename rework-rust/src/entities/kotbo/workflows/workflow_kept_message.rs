use runique::prelude::*;

// Message publié par une étape « Tenir un message à jour », modifié ensuite
// à chaque passage au lieu d'en publier un nouveau.
model! {
    WorkflowKeptMessage,
    table: "workflow_kept_messages",
    pk: id => Pk,
    {
        workflow_id: Pk [required],
        node_id: text [required],
        channel_id: text [required],
        message_id: text [required],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Workflow via workflow_id [cascade],
    },
    meta: {
        unique_together: [(workflow_id, node_id)],
    },
}
