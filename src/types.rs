//! `BackpackTypes`: every backpack skin, its saved meta byte, its texture and its properties (generated from the
//! Java enum, in its order).

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BackpackType {
    /// The enum name in lower case (`brown_mushroom`): the lang key `adventurebackpack:skin.name.<id>` and the
    /// skin's id in commands and recipes.
    pub id: &'static str,
    /// `TAG_TYPE`, the byte saved in the backpack's data.
    pub meta: u8,
    /// The Java texture name (`BrownMushroom`, textures/backpack/<skin>.png).
    pub skin: &'static str,
    pub special: bool,
    pub removal: bool,
    pub tile: bool,
    pub night_vision: bool,
}

pub(crate) const TYPES: &[BackpackType] = &[
    BackpackType { id: "standard", meta: 0, skin: "Standard", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "bat", meta: 2, skin: "Bat", special: true, removal: true, tile: false, night_vision: true },
    BackpackType { id: "black", meta: 3, skin: "Black", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "blaze", meta: 4, skin: "Blaze", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "blue", meta: 14, skin: "Blue", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "bookshelf", meta: 15, skin: "Bookshelf", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "brown", meta: 16, skin: "Brown", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "brown_mushroom", meta: 43, skin: "BrownMushroom", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "cactus", meta: 17, skin: "Cactus", special: true, removal: false, tile: true, night_vision: false },
    BackpackType { id: "cake", meta: 18, skin: "Cake", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "carrot", meta: 5, skin: "Carrot", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "chest", meta: 19, skin: "Chest", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "chicken", meta: 28, skin: "Chicken", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "coal", meta: 6, skin: "Coal", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "cookie", meta: 20, skin: "Cookie", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "cow", meta: 1, skin: "Cow", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "creeper", meta: 64, skin: "Creeper", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "cyan", meta: 21, skin: "Cyan", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "deluxe", meta: 25, skin: "Deluxe", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "diamond", meta: 7, skin: "Diamond", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "dragon", meta: 22, skin: "Dragon", special: true, removal: true, tile: false, night_vision: true },
    BackpackType { id: "egg", meta: 23, skin: "Egg", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "electric", meta: 24, skin: "Electric", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "emerald", meta: 8, skin: "Emerald", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "end", meta: 27, skin: "End", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "enderman", meta: 26, skin: "Enderman", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "ghast", meta: 30, skin: "Ghast", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "glowstone", meta: 37, skin: "Glowstone", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "gold", meta: 9, skin: "Gold", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "gray", meta: 31, skin: "Gray", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "green", meta: 32, skin: "Green", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "haybale", meta: 33, skin: "Haybale", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "horse", meta: 34, skin: "Horse", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "iron", meta: 10, skin: "Iron", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "iron_golem", meta: 11, skin: "IronGolem", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "lapis", meta: 12, skin: "Lapis", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "leather", meta: 35, skin: "Leather", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "light_blue", meta: 36, skin: "LightBlue", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "light_gray", meta: 38, skin: "LightGray", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "lime", meta: 39, skin: "Lime", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "magenta", meta: 40, skin: "Magenta", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "magma_cube", meta: 41, skin: "MagmaCube", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "melon", meta: 42, skin: "Melon", special: true, removal: false, tile: true, night_vision: false },
    BackpackType { id: "modded_network", meta: 76, skin: "ModdedNetwork", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "mooshroom", meta: 45, skin: "Mooshroom", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "nether", meta: 46, skin: "Nether", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "obsidian", meta: 48, skin: "Obsidian", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "ocelot", meta: 29, skin: "Ocelot", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "orange", meta: 49, skin: "Orange", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "overworld", meta: 50, skin: "Overworld", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "pig", meta: 53, skin: "Pig", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "pigman", meta: 51, skin: "Pigman", special: true, removal: true, tile: false, night_vision: false },
    BackpackType { id: "pink", meta: 52, skin: "Pink", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "pumpkin", meta: 54, skin: "Pumpkin", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "purple", meta: 55, skin: "Purple", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "quartz", meta: 56, skin: "Quartz", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "rainbow", meta: 57, skin: "Rainbow", special: true, removal: true, tile: false, night_vision: false },
    BackpackType { id: "red", meta: 58, skin: "Red", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "red_mushroom", meta: 44, skin: "RedMushroom", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "redstone", meta: 13, skin: "Redstone", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "sandstone", meta: 59, skin: "Sandstone", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "sheep", meta: 60, skin: "Sheep", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "silverfish", meta: 61, skin: "Silverfish", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "skeleton", meta: 65, skin: "Skeleton", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "slime", meta: 67, skin: "Slime", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "snow", meta: 68, skin: "Snow", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "spider", meta: 69, skin: "Spider", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "sponge", meta: 70, skin: "Sponge", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "squid", meta: 62, skin: "Squid", special: true, removal: true, tile: false, night_vision: true },
    BackpackType { id: "sunflower", meta: 63, skin: "Sunflower", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "villager", meta: 71, skin: "Villager", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "white", meta: 72, skin: "White", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "wither", meta: 47, skin: "Wither", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "wither_skeleton", meta: 66, skin: "WitherSkeleton", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "wolf", meta: 73, skin: "Wolf", special: true, removal: false, tile: false, night_vision: false },
    BackpackType { id: "yellow", meta: 74, skin: "Yellow", special: false, removal: false, tile: false, night_vision: false },
    BackpackType { id: "zombie", meta: 75, skin: "Zombie", special: false, removal: false, tile: false, night_vision: false },
];

/// `UNKNOWN`'s meta: the null object, read as STANDARD.
pub(crate) const UNKNOWN_META: u8 = 127;
pub(crate) const STANDARD: &BackpackType = &TYPES[0];

/// `BackpackTypes.getType(meta)`: an unknown meta (or UNKNOWN) reads as STANDARD, as `getType(ItemStack)` normalises it.
pub(crate) fn by_meta(meta: u8) -> &'static BackpackType {
    TYPES.iter().find(|t| t.meta == meta).unwrap_or(STANDARD)
}

pub(crate) fn by_id(id: &str) -> Option<&'static BackpackType> {
    TYPES.iter().find(|t| t.id == id)
}

pub(crate) fn by_skin(skin: &str) -> Option<&'static BackpackType> {
    TYPES.iter().find(|t| t.skin == skin)
}

impl BackpackType {
    /// `BackpackTypes.Props.POTION_EFFECT`: SPECIAL and REMOVAL.
    pub fn potion_effect(&self) -> bool {
        self.special && self.removal
    }
    /// The skin texture: `assets/adventurebackpack/textures/entity/backpack/<id>.png`.
    pub fn texture(&self) -> String {
        format!("adventurebackpack:entity/backpack/{}", self.id)
    }
    /// The lang key of its name.
    pub fn lang_key(&self) -> String {
        format!("adventurebackpack:skin.name.{}", self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metas_unique() {
        let mut seen = std::collections::HashSet::new();
        for t in TYPES {
            assert!(seen.insert(t.meta), "duplicate meta {}", t.meta);
            assert!(t.meta < UNKNOWN_META);
        }
        assert_eq!(TYPES.len(), 77);
    }
}
