// SPDX-License-Identifier: AGPL-3.0-only

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ShotReason(u32);

impl ShotReason {
    pub const REMOVED_GREEN_TINT: Self = Self(1 << 0);
    pub const REMOVED_MAGENTA_TINT: Self = Self(1 << 1);
    pub const REMOVED_WARM_CAST: Self = Self(1 << 2);
    pub const REMOVED_COOL_CAST: Self = Self(1 << 3);
    pub const DEEPENED_BLACKS: Self = Self(1 << 4);
    pub const BRIGHTENED_WHITES: Self = Self(1 << 5);
    pub const OPENED_SHADOWS: Self = Self(1 << 6);
    pub const LIFTED_CONTRAST: Self = Self(1 << 7);
    pub const LIFTED_COLOUR: Self = Self(1 << 8);
    pub const HELD_BACK_NOISE: Self = Self(1 << 9);
    pub const PROTECTED_FACES: Self = Self(1 << 10);
    pub const PROTECTED_SCENE: Self = Self(1 << 11);
    pub const DRIFT_BLENDED: Self = Self(1 << 12);
    pub const SAME_EVENT_MATCHED: Self = Self(1 << 13);
    pub const NO_CAST_FOUND: Self = Self(1 << 14);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }

    pub const fn is_disjoint(self, other: Self) -> bool {
        self.0 & other.0 == 0
    }

    pub fn insert(&mut self, flag: Self) {
        self.0 |= flag.0;
    }

    pub fn remove(&mut self, flag: Self) {
        self.0 &= !flag.0;
    }
}
