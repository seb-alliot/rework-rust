//! The settings that take one value out of a few, as the database and the page name them.

/// An enum whose values each have a name: `name()` writes it, `named()` reads it.
macro_rules! named {
    (
        $(#[$about:meta])*
        $kind:ident { $($(#[$about_value:meta])* $value:ident = $name:literal),+ $(,)? }
    ) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($(#[$about_value])* $value),+
        }

        impl $kind {
            /// In the order they are shown.
            pub const ALL: &'static [Self] = &[$(Self::$value),+];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$value => $name),+
                }
            }

            /// `None` for a name nobody knows.
            pub fn named(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|value| value.name() == name)
            }
        }
    };
}

pub(crate) use named;
