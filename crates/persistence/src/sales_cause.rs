//! Why an estimated sale was recorded.

/// Why a `sales_est` row exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SalesCause {
    /// A listing that is still there lists fewer units: the difference was sold.
    Decrease,
    /// A listing vanished before it could have expired: its whole quantity was sold.
    Vanished,
}

impl SalesCause {
    /// Every cause.
    pub const ALL: [Self; 2] = [Self::Decrease, Self::Vanished];

    /// The stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Decrease => "decrease",
            Self::Vanished => "vanished",
        }
    }
}
