//! The category tree: item classes with their subclasses.

use rauction_domain::ItemClass;

use crate::error::PersistenceError;
use crate::pool::Db;

/// Every class by ID with its subclasses by ID. A class without subclasses is
/// included with an empty list.
///
/// # Errors
/// [`PersistenceError::Sqlx`] on database failure.
pub async fn categories(db: &Db) -> Result<Vec<ItemClass>, PersistenceError> {
    let rows = sqlx::query!(
        "SELECT c.id AS class_id, c.name AS class_name, s.id AS \"sub_id?\", s.name AS \"sub_name?\" \
         FROM item_classes c LEFT JOIN item_subclasses s ON s.class_id = c.id \
         ORDER BY c.id, s.id"
    )
    .fetch_all(&**db)
    .await?;
    let mut classes: Vec<ItemClass> = Vec::new();
    for row in rows {
        if classes.last().is_none_or(|last| last.id != row.class_id) {
            classes.push(ItemClass {
                id: row.class_id,
                name: row.class_name,
                subclasses: Vec::new(),
            });
        }
        if let (Some(id), Some(name), Some(class)) = (row.sub_id, row.sub_name, classes.last_mut())
        {
            class.subclasses.push((id, name));
        }
    }
    Ok(classes)
}
