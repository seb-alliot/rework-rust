use runique::prelude::*;

model! {
    DoingListItem,
    table: "doing_list_items",
    pk: id => Pk,
    {
        list_id: Pk [required],
        guild_id: text [required],
        column_id: Pk [required],
        title: text [required],
        position: int [default: 0],
        // Numéro dans la liste : avec la clé de la liste, la référence BOUT-12.
        number: int [required],
        // TASK, BUG, STORY, EPIC
        kind: text [default: "TASK"],
        // Points d'estimation.
        estimate: int [nullable],

        // Carte parente (sous-tâche d'une story, story d'une epic), dans la même liste.
        parent_id: Pk [nullable],

        description: text [nullable],
        // LOW, MEDIUM, HIGH ; nul = sans priorité.
        priority: text [nullable],
        due_date: timestamp_tz [nullable],
        labels: json [default: "[]"],
        // [{ id, text, done }]
        checklist: json [default: "[]"],

        // Élément d'un module relié ; nuls pour une tâche libre. Le titre est une
        // copie prise à l'épinglage : la liste reste lisible si la source disparaît.
        source_module: text [nullable],
        source_id: text [nullable],

        // Tâche du planning qui porte l'attribution : la carte attribuée à quelqu'un
        // apparaît dans son planning, et inversement. Une tâche n'est que sur une carte.
        staff_task_id: Pk [nullable, unique],

        created_by_id: text [required],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],

        // « Dans quelles listes est ce ticket ? », posé depuis la page du module.
    },
    relations: {
        belongs_to: DoingListItem via parent_id [set_null],
        belongs_to: StaffTask via staff_task_id [set_null],
        belongs_to: DoingList via list_id [cascade],
        belongs_to: DoingListColumn via column_id [cascade],
        has_many: DoingListItem via parent_id as children,
        has_many: DoingListItemLink via from_id as links_from,
        has_many: DoingListItemLink via to_id as links_to,
        has_many: DoingListEvent via item_id as events,
    },
    meta: {
        unique_together: [
            (list_id, source_module, source_id),
            (list_id, number),
        ],
        indexes: [
            (column_id, position),
            (parent_id),
            (guild_id, source_module, source_id),
        ],
    },
}
