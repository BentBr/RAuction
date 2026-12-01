//! Newtype IDs: pass the newtype, never a bare integer.

use std::fmt;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident($inner:ty)) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub $inner);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(
    /// Blizzard's connected-realm / auction house ID.
    HouseId(i32)
);
id_type!(
    /// Blizzard item ID.
    ItemId(i32)
);
id_type!(
    /// Blizzard auction ID.
    AuctionId(i64)
);
id_type!(
    /// Our own scan row ID.
    ScanId(i64)
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_display_their_number() {
        assert_eq!(HouseId(2).to_string(), "2", "house");
        assert_eq!(ItemId(19019).to_string(), "19019", "item");
        assert_eq!(AuctionId(i64::MAX).to_string(), i64::MAX.to_string(), "auction");
        assert_eq!(ScanId(7).to_string(), "7", "scan");
    }

    #[test]
    fn ids_are_ordered_and_hashable() {
        let mut set = std::collections::HashSet::new();
        set.insert(ItemId(1));
        assert!(set.contains(&ItemId(1)), "hash and eq agree");
        assert!(ItemId(1) < ItemId(2), "ordered by number");
    }
}
