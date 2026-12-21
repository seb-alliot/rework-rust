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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("repo")).string().not_null())
                    .col(ColumnDef::new(Alias::new("branch")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("discordChannelId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("mention")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("notifyCommits"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notifyReleases"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notifyPullRequests"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notifyIssues"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("commitMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("releaseMessage")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("pullRequestMessage"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("issueMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("lastCommitSha")).string().null())
                    .col(ColumnDef::new(Alias::new("lastReleaseId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("lastPullNumber"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lastIssueNumber"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("github_repo_follows_guildId_fkey")
                            .from(Alias::new("github_repo_follows"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("github_repo_follows_guildId_repo_key")
                    .table(Alias::new("github_repo_follows"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("repo"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("github_repo_follows_repo_idx")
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
