//! What things are made of: for shots, crashes, footsteps and shaders.

/// How a matter gives way when something hits it hard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Break {
    /// Chips fly off and a pit is left.
    Chips,
    /// A skin crumbles and shows what is under it.
    Crumbles,
    /// It shatters.
    Shatters,
    /// It splinters.
    Splinters,
    /// It dents, is pierced, rings.
    Dents,
    /// It is ploughed or scattered.
    Scatters,
    /// It lets through and closes again.
    Yields,
}

macro_rules! matters {
    ($($(#[$doc:meta])* $variant:ident = $name:literal, $breaks:ident;)*) => {
        /// What a piece of the world is made of. The list is the one of the
        /// package of the map, which may grow: what we do not know is
        /// [`Matter::Other`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u8)]
        pub enum Matter { $($(#[$doc])* $variant,)* }

        impl Matter {
            /// Every matter, in a fixed order.
            pub const ALL: &[Self] = &[$(Self::$variant),*];

            /// The matter with this name in the package; `Other` for a new one.
            pub fn named(name: &str) -> Self {
                match name { $($name => Self::$variant,)* _ => Self::Other }
            }

            /// How it gives way.
            pub fn breaks(self) -> Break {
                match self { $(Self::$variant => Break::$breaks,)* }
            }
        }
    };
}

matters! {
    /// Plaster on a wall.
    Plaster = "plaster", Crumbles;
    /// Fired brick, bare.
    Brick = "brick", Chips;
    /// Building stone.
    Stone = "stone", Chips;
    /// Marble.
    Marble = "marble", Chips;
    /// Roof tiles.
    Terracotta = "terracotta", Chips;
    /// Glass.
    Glass = "glass", Shatters;
    /// Timber: doors, shutters, benches, trunks.
    Wood = "wood", Splinters;
    /// Iron and steel.
    Iron = "iron", Dents;
    /// Bronze.
    Bronze = "bronze", Dents;
    /// Stone laid to walk on.
    Paving = "paving", Chips;
    /// Asphalt and the paint on it.
    Asphalt = "asphalt", Scatters;
    /// Gravel.
    Gravel = "gravel", Scatters;
    /// Earth and what grows low on it.
    Earth = "earth", Scatters;
    /// Water.
    Water = "water", Yields;
    /// Leaves.
    Foliage = "foliage", Yields;
    /// Something the map has and we do not know yet.
    Other = "", Chips;
}

impl Matter {
    /// Whether a shot goes on through it. Only leaves let it by: panes are
    /// drawn on the wall, and behind them the houses of the map are empty.
    pub fn lets_shots_through(self) -> bool {
        self == Self::Foliage
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_the_package_are_known_and_new_ones_are_other() {
        assert_eq!(Matter::named("plaster"), Matter::Plaster);
        assert_eq!(Matter::named("foliage"), Matter::Foliage);
        assert_eq!(Matter::named("moonstone"), Matter::Other);
        assert_eq!(Matter::ALL.len(), 16);
        assert_eq!(Matter::Iron.breaks(), Break::Dents);
        let through = Matter::ALL
            .iter()
            .filter(|matter| matter.lets_shots_through());
        assert_eq!(through.count(), 1);
    }
}
