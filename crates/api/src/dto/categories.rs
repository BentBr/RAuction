use rauction_domain::ItemClass;
use serde::Serialize;
use utoipa::ToSchema;

/// An item class with its subclasses.
#[derive(Debug, Serialize, ToSchema)]
pub struct CategoryDto {
    pub id: i32,
    pub name: String,
    pub subclasses: Vec<SubclassDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubclassDto {
    pub id: i32,
    pub name: String,
}

impl From<ItemClass> for CategoryDto {
    fn from(class: ItemClass) -> Self {
        Self {
            id: class.id,
            name: class.name,
            subclasses: class
                .subclasses
                .into_iter()
                .map(|(id, name)| SubclassDto { id, name })
                .collect(),
        }
    }
}
