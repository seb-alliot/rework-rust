//! `POST /api/admin/whitelabel/{instance_id}/guilds`: gives a brand a server to
//! serve. The bot's route (`admin.ts`).
use runique::{prelude::*, translation::t};

use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_servers::guild;
use form_shared::refuse;

const SERVER: &str = "guildId";
const INVALID: &str = "api.server_id_invalid";

/// By hand: `guildId` is the key of the server whose `instance_id` changes.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BrandServer {
    pub form: Forms,
}

impl BrandServer {
    pub const NAME: &'static str = "brand_server";

    /// In place of `save`: gives the server to the brand of the address,
    /// `{instance_id}`. `false` when Kotbo doesn't know the server.
    pub async fn attach<C: ConnectionTrait>(
        &self,
        db: &C,
        request: &Request,
    ) -> Result<bool, Failure> {
        let missing = || Failure::refused(StatusCode::NOT_FOUND, &t("api.whitelabel_not_found"));
        let instance_id = request.get_path("instance_id").ok_or_else(missing)?;
        let changes = guild::ActiveModel {
            instance_id: Set(Some(instance_id.to_string())),
            updated_at: Set(now()),
            ..Default::default()
        };
        let changed = guild::Entity::update_many()
            .set(changes)
            .filter(guild::Column::Id.eq(self.form.fields()[SERVER].value()))
            .exec(db)
            .await?;
        Ok(changed.rows_affected > 0)
    }
}

impl FormAccess for BrandServer {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let mut server = TextField::text(SERVER).placeholder(&t("dashboard.cns_wl_attach_ph"));
        server.set_required(true, Some(&t(INVALID)));
        form.field(&server);
    }
}

#[async_trait]
impl RuniqueForm for BrandServer {
    async fn clean_field(&mut self, name: &str) -> bool {
        name != SERVER
            || is_discord_id(self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, INVALID)
    }
}
