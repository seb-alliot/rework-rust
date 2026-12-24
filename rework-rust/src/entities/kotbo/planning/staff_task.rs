use runique::prelude::*;

model! {
    StaffTask,
    table: "staff_tasks",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        TaskStatus as "TaskStatus": [
            Pending = "PENDING",
            InProgress = "IN_PROGRESS",
            Completed = "COMPLETED",
        ],
        TaskPriority as "TaskPriority": [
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
        due_date: timestamp [nullable],
        // Length shown in the planning (null = 1 hour).
        duration_minutes: int [nullable],

        // ID du StaffMember assigné
        assignee_id: Pk [required],
        // ID du StaffMember créateur
        creator_id: Pk [required],

        // Carte de liste de suivi qui porte cette tâche, s'il y en a une.

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via assignee_id [cascade, cascade] as "staff_tasks_assigneeId_fkey",
        belongs_to: StaffMember via creator_id [cascade, cascade] as "staff_tasks_creatorId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_tasks_guildId_fkey",
        has_one: DoingListItem via staff_task_id as doing_list_item,
        has_many: StaffReminder via task_id as reminders,
    },
    meta: {
        indexes: [
            (guild_id, assignee_id) as "staff_tasks_guildId_assigneeId_idx",
        ],
    },
}
