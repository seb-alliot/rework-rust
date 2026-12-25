//! `cargo run -- seed`: the starting data of a new database, those of the
//! bot's `seed.ts`. What is already there is kept: it can be run again.
use runique::prelude::*;
use sea_orm::TransactionTrait;

use base::common::database::db::now;
use entities_community_life::developer_excuse;
use entities_protection::banned_word;

#[derive(Deserialize)]
struct Excuse {
    text: String,
    category: String,
}

#[derive(Deserialize)]
struct Word {
    word: String,
    category: String,
}

/// Writes everything, or nothing when it fails.
pub async fn run(db: &DatabaseConnection) -> Result<(), Box<dyn std::error::Error>> {
    let excuses: Vec<Excuse> = serde_json::from_str(include_str!("excuses.json"))?;
    let words: Vec<Word> = serde_json::from_str(include_str!("banned_words.json"))?;

    let transaction = db.begin().await?;

    let mut known: HashSet<String> = developer_excuse::Entity::find()
        .select_only()
        .column(developer_excuse::Column::Text)
        .filter(developer_excuse::Column::Language.eq("fr"))
        .into_tuple::<String>()
        .all(&transaction)
        .await?
        .into_iter()
        .collect();
    // A bulk insert skips `before_save`, which makes the keys: they are set
    // here. The database fills the creation dates.
    let excuses: Vec<developer_excuse::ActiveModel> = excuses
        .into_iter()
        .filter(|excuse| known.insert(excuse.text.clone()))
        .map(|excuse| developer_excuse::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            text: Set(excuse.text),
            language: Set("fr".to_string()),
            category: Set(Some(excuse.category)),
            ..Default::default()
        })
        .collect();
    let excuses_added = excuses.len();
    developer_excuse::Entity::insert_many(excuses)
        .exec_without_returning(&transaction)
        .await?;

    // Without a server, a word is banned for all of them.
    let mut known: HashSet<String> = banned_word::Entity::find()
        .select_only()
        .column(banned_word::Column::Word)
        .filter(banned_word::Column::GuildId.is_null())
        .into_tuple::<String>()
        .all(&transaction)
        .await?
        .into_iter()
        .collect();
    let words: Vec<banned_word::ActiveModel> = words
        .into_iter()
        .filter(|word| known.insert(word.word.clone()))
        .map(|word| banned_word::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            word: Set(word.word),
            category: Set(word.category),
            enabled: Set(true),
            updated_at: Set(now()),
            ..Default::default()
        })
        .collect();
    let words_added = words.len();
    banned_word::Entity::insert_many(words)
        .exec_without_returning(&transaction)
        .await?;

    transaction.commit().await?;
    println!("Données de départ : {excuses_added} excuses et {words_added} mots bannis ajoutés");
    Ok(())
}
