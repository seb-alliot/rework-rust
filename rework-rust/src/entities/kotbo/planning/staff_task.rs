use runique::prelude::*;

model! {
    StaffTask,
    table: "staff_tasks",
    pk: id => Pk,
    enums: {
        TaskStatus: [
            Pending = "PENDING",
            InProgress = "IN_PROGRESS",
            Completed = "COMPLETED",
        ],
        TaskPriority: [
            Low = "LOW",
            Medium = "MEDIUM",
            High = "HIGH",
        ],
    },
    {
        guild_id: text [required],
        title: text [required],
        description: text [nullable],
        status: choice [enum(TaskStatus), default: "PENDING"],
        priority: choice [enum(TaskPriority), default: "MEDIUM"],
        due_date: timestamp_tz [nullable],

        // ID du StaffMember assigné
        assignee_id: Pk [required],
        // ID du StaffMember créateur
        creator_id: Pk [required],

        // Carte de liste de suivi qui porte cette tâche, s'il y en a une.

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via assignee_id [cascade],
        belongs_to: StaffMember via creator_id [cascade],
        belongs_to: Guild via guild_id [cascade],
        has_one: DoingListItem via staff_task_id as doing_list_item,
        has_many: StaffReminder via task_id as reminders,
    },
    meta: {
        indexes: [(guild_id, assignee_id)],
    },
}
