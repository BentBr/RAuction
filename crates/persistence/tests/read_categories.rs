//! The category tree.

mod common;

use common::TestDb;
use rauction_domain::ItemClass;
use rauction_persistence::Db;
use rauction_persistence::catalogue::upsert_classes;
use rauction_persistence::read::categories;

fn class(id: i32, name: &str, subclasses: &[(i32, &str)]) -> ItemClass {
    ItemClass {
        id,
        name: name.to_owned(),
        subclasses: subclasses
            .iter()
            .map(|&(sub_id, sub_name)| (sub_id, sub_name.to_owned()))
            .collect(),
    }
}

/// `(class id, class name, [(subclass id, subclass name)])`.
type Shape = (i32, String, Vec<(i32, String)>);

#[tokio::test]
async fn categories_list_classes_with_their_subclasses_in_id_order() {
    let db = TestDb::new().await;
    let handle = Db::from(db.pool.clone());
    assert!(categories(&handle).await.unwrap().is_empty(), "nothing stored yet");
    upsert_classes(
        &db.pool,
        &[
            class(9, "Recipe", &[]),
            class(2, "Weapon", &[(8, "Axe"), (7, "Sword")]),
            class(0, "Consumable", &[(1, "Potion")]),
        ],
    )
    .await
    .unwrap();

    let tree = categories(&handle).await.unwrap();

    let shape: Vec<Shape> = tree.into_iter().map(|c| (c.id, c.name, c.subclasses)).collect();
    let expected: Vec<Shape> = vec![
        (0, "Consumable".to_owned(), vec![(1, "Potion".to_owned())]),
        (2, "Weapon".to_owned(), vec![(7, "Sword".to_owned()), (8, "Axe".to_owned())]),
        (9, "Recipe".to_owned(), Vec::new()),
    ];
    assert_eq!(shape, expected, "classes and subclasses in id order, a class may have none");
    db.teardown().await;
}
