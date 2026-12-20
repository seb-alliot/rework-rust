// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("github_repo_follows"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("repo")).string().not_null())
                    .col(ColumnDef::new(Alias::new("branch")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("discord_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("mention")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("notify_commits"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notify_releases"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notify_pull_requests"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notify_issues"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("commit_message")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("release_message"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("pull_request_message"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("issue_message")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("last_commit_sha"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_release_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_pull_number"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_issue_number"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("github_repo_follows_guild_id_guilds_fkey")
                            .from(Alias::new("github_repo_follows"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("github_repo_follows_guild_id_repo_uniq")
                    .table(Alias::new("github_repo_follows"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("repo"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_github_repo_follows_repo")
                    .table(Alias::new("github_repo_follows"))
                    .col(Alias::new("repo"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("github_repo_follows"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
