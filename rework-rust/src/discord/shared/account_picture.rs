//! The picture of an account, whatever its member chose for the server.
use twilight_model::user::User as SeenUser;

use base_discord::server_content::server::User;
use base_discord_people::identities::{IMAGES, image_format, usual_avatar};

pub trait AccountPicture {
    fn account_id(&self) -> String;

    /// `None` for who never chose a picture.
    fn picture_hash(&self) -> Option<String>;

    /// Moving when the picture is, in the usual size of Discord.
    fn picture(&self) -> String {
        self.picture_ending("")
    }

    /// [`Self::picture`], in `size` pixels.
    fn picture_in(&self, size: u16) -> String {
        self.picture_ending(&format!("?size={size}"))
    }

    /// Never moving, for the drawings of the bot.
    fn still_picture(&self, size: u16) -> String {
        let id = self.account_id();
        match self.picture_hash() {
            Some(hash) => format!("{IMAGES}/avatars/{id}/{hash}.png?size={size}"),
            None => usual_avatar(&id),
        }
    }

    fn picture_ending(&self, ending: &str) -> String {
        let id = self.account_id();
        match self.picture_hash() {
            Some(hash) => {
                let kind = image_format(&hash);
                format!("{IMAGES}/avatars/{id}/{hash}.{kind}{ending}")
            }
            None => usual_avatar(&id),
        }
    }
}

impl AccountPicture for SeenUser {
    fn account_id(&self) -> String {
        self.id.to_string()
    }

    fn picture_hash(&self) -> Option<String> {
        self.avatar.map(|hash| hash.to_string())
    }
}

impl AccountPicture for User {
    fn account_id(&self) -> String {
        self.id.clone()
    }

    fn picture_hash(&self) -> Option<String> {
        self.avatar.clone()
    }
}
