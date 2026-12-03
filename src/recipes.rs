//! The backpack skin recipes as a Sunrise crafting recipe kind (`adventurebackpack:backpack_skin`).
//!
//! Java's `ShapedBackpackRecipe` (a `ShapedOreRecipe`) crafts a typed backpack from a backpack in the middle and the
//! skin's items around it, and moves the ingredient backpack's inventory into the result (`getCraftingResult`: the
//! first backpack of the grid that has an inventory list; tanks are not copied, as in Java). A data-only recipe
//! can't copy a component, so this kind matches a shaped pattern (mirrored too, like `ShapedOreRecipe`) and builds
//! the result's `adventurebackpack:wearable_data` itself.
//!
//! Recipe JSON (the `type` is removed by the loader):
//! `{"skin": "cow", "pattern": ["BLB", "BaB", "LML"], "key": {"B": "minecraft:beef", "a": "adventurebackpack:adventure_backpack", ...}}`
//! A key is an item id, an `#item_tag` or a list of those. The recipes are written by `tools/gen_recipes.py`, which
//! also lists every ingredient id in `recipe_ingredients.rs`: the callbacks get no host, so the ids are resolved to
//! keys once, in `register`.

use crate::core::*;
use crate::recipe_ingredients;
use crate::types::TYPES;
use mod_api::serde_json::{self, Value};
use mod_api::*;
use std::collections::HashMap;

pub(crate) const KIND: &str = "adventurebackpack:backpack_skin";

/// A recipe as written: the skin and the pattern with the ingredient names (resolved by `bind`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parsed {
    pub skin: String,
    pub width: usize,
    pub height: usize,
    /// Row-major; `None` is an empty cell, `Some(i)` an index into `ingredients`.
    pub cells: Vec<Option<usize>>,
    /// Each ingredient: its item ids and `#`-less tag ids.
    pub ingredients: Vec<(Vec<String>, Vec<String>)>,
}

/// Reads the recipe JSON (without `type`).
pub(crate) fn parse(json: &str) -> Result<Parsed, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let skin = v.get("skin").and_then(Value::as_str).ok_or("missing skin")?.to_owned();
    let rows = v.get("pattern").and_then(Value::as_array).ok_or("missing pattern")?;
    let key = v.get("key").and_then(Value::as_object).ok_or("missing key")?;
    let height = rows.len();
    let width = rows.first().and_then(Value::as_str).map_or(0, |r| r.chars().count());
    if height == 0 || width == 0 {
        return Err("empty pattern".into());
    }
    let mut ingredients: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    let mut by_char: HashMap<char, usize> = HashMap::new();
    for (k, val) in key {
        let mut chars = k.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return Err(format!("bad key symbol {k:?}")) };
        if c == ' ' {
            return Err("the symbol ' ' is the empty cell".into());
        }
        let names: Vec<&str> = match val {
            Value::String(s) => vec![s.as_str()],
            Value::Array(a) => a.iter().map(|x| x.as_str().ok_or("bad ingredient")).collect::<Result<_, _>>()?,
            _ => return Err(format!("bad ingredient for {k:?}")),
        };
        let (mut items, mut tags) = (Vec::new(), Vec::new());
        for n in names {
            match n.strip_prefix('#') {
                Some(t) => tags.push(t.to_owned()),
                None => items.push(n.to_owned()),
            }
        }
        by_char.insert(c, ingredients.len());
        ingredients.push((items, tags));
    }
    let mut cells = Vec::with_capacity(width * height);
    for row in rows {
        let row = row.as_str().ok_or("bad pattern row")?;
        if row.chars().count() != width {
            return Err("pattern rows differ in width".into());
        }
        for c in row.chars() {
            if c == ' ' {
                cells.push(None);
            } else {
                cells.push(Some(*by_char.get(&c).ok_or_else(|| format!("no key for {c:?}"))?));
            }
        }
    }
    // Shrink to the used box, as vanilla's ShapedRecipePattern does: "AB " is 2 wide and fits shifted right.
    let used_col = |x: usize| (0..height).any(|y| cells[y * width + x].is_some());
    let used_row = |y: usize| (0..width).any(|x| cells[y * width + x].is_some());
    let (Some(x0), Some(y0)) = ((0..width).find(|&x| used_col(x)), (0..height).find(|&y| used_row(y))) else {
        return Err("empty pattern".into());
    };
    let x1 = (0..width).rev().find(|&x| used_col(x)).unwrap_or(x0);
    let y1 = (0..height).rev().find(|&y| used_row(y)).unwrap_or(y0);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let cells = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (y, x))).map(|(y, x)| cells[y * width + x]).collect();
    Ok(Parsed { skin, width: w, height: h, cells, ingredients })
}

/// `ShapedOreRecipe.checkMatch`: the pattern anywhere in the grid (every cell outside it empty), mirrored or not.
/// `ok(ingredient, stack)` says whether a stack satisfies an ingredient.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pattern_matches<I, S>(
    width: usize,
    height: usize,
    cells: &[Option<usize>],
    ingredients: &[I],
    grid_w: usize,
    grid_h: usize,
    grid: &[Option<S>],
    ok: &dyn Fn(&I, &S) -> bool,
) -> bool {
    if width > grid_w || height > grid_h || grid.len() != grid_w * grid_h {
        return false;
    }
    for oy in 0..=(grid_h - height) {
        for ox in 0..=(grid_w - width) {
            for mirror in [false, true] {
                let fits = (0..grid_h).all(|gy| {
                    (0..grid_w).all(|gx| {
                        let cell = grid[gy * grid_w + gx].as_ref();
                        let inside = gx >= ox && gy >= oy && gx - ox < width && gy - oy < height;
                        if !inside {
                            return cell.is_none();
                        }
                        let (px, py) = (gx - ox, gy - oy);
                        let px = if mirror { width - 1 - px } else { px };
                        match (cells[py * width + px], cell) {
                            (None, None) => true,
                            (Some(i), Some(s)) => ok(&ingredients[i], s),
                            _ => false,
                        }
                    })
                });
                if fits {
                    return true;
                }
            }
        }
    }
    false
}

struct Bound {
    meta: u8,
    ingredients: Vec<(Vec<ItemKey>, Vec<TagKey<ItemKey>>)>,
    parsed: Parsed,
    raw: String,
}

/// The recipe kind: the ids resolved at registration.
struct SkinKind {
    items: HashMap<String, ItemKey>,
    tags: HashMap<String, TagKey<ItemKey>>,
}

impl SkinKind {
    fn backpack(&self) -> Option<ItemKey> {
        self.items.get(BACKPACK).copied()
    }
}

impl CraftingRecipeKind for SkinKind {
    type Value = Bound;

    fn decode(&self, json: &str) -> Result<Bound, String> {
        let parsed = parse(json)?;
        let meta = TYPES.iter().find(|t| t.id == parsed.skin).ok_or_else(|| format!("unknown skin {}", parsed.skin))?.meta;
        let mut ingredients = Vec::new();
        for (items, tags) in &parsed.ingredients {
            let items = items
                .iter()
                .map(|i| self.items.get(i).copied().ok_or_else(|| format!("item {i} is not in recipe_ingredients.rs")))
                .collect::<Result<Vec<_>, _>>()?;
            let tags = tags
                .iter()
                .map(|t| self.tags.get(t).copied().ok_or_else(|| format!("tag {t} is not in recipe_ingredients.rs")))
                .collect::<Result<Vec<_>, _>>()?;
            ingredients.push((items, tags));
        }
        Ok(Bound { meta, ingredients, parsed, raw: json.to_owned() })
    }

    fn write(&self, value: &Bound) -> Result<String, String> {
        Ok(value.raw.clone())
    }

    fn matches(&self, cx: &dyn LoopContext, value: &Bound, grid: CraftingGrid) -> bool {
        let ok = |ing: &(Vec<ItemKey>, Vec<TagKey<ItemKey>>), s: &ItemStack| {
            ing.0.contains(&s.item()) || ing.1.iter().any(|t| cx.is_in_tag(s.item(), *t) == Some(true))
        };
        pattern_matches(
            value.parsed.width,
            value.parsed.height,
            &value.parsed.cells,
            &value.ingredients,
            grid.width as usize,
            grid.height as usize,
            &grid.cells,
            &ok,
        )
    }

    fn assemble(&self, cx: &dyn LoopContext, value: &Bound, grid: CraftingGrid) -> Option<ItemStack> {
        if !self.matches(cx, value, grid.clone()) {
            return None;
        }
        let backpack = self.backpack()?;
        let mut data = Compound::new();
        set(&mut data, TAG_TYPE, Tag::Byte(value.meta as i8));
        // ShapedBackpackRecipe.getCraftingResult: the first ingredient backpack with an inventory list gives it.
        for cell in grid.cells.iter().flatten() {
            if cell.item() != backpack {
                continue;
            }
            if let Some(inventory) = cell.get(&WearableData).and_then(|d| d.get(&key(TAG_INVENTORY)).cloned()) {
                data.insert(key(TAG_INVENTORY), inventory);
                break;
            }
        }
        let mut out = ItemStack::new(backpack, 1)?;
        out.set(&WearableData, data).ok()?;
        Some(out)
    }
}

/// Registers the kind, resolving every ingredient id (from `Hooks::register`).
pub(crate) fn register(r: &mut dyn Registrar) {
    let mut items = HashMap::new();
    for id in recipe_ingredients::ITEMS {
        items.insert((*id).to_owned(), r.item_key(id));
    }
    let mut tags = HashMap::new();
    for id in recipe_ingredients::TAGS {
        tags.insert((*id).to_owned(), r.tag_key(id).typed::<ItemKey>());
    }
    r.register_crafting_recipe_serializer(KIND, SkinKind { items, tags });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn recipe_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/adventurebackpack/recipe")
    }

    fn skin_recipes() -> Vec<(String, Parsed)> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(recipe_dir()).unwrap() {
            let p = e.unwrap().path();
            let text = std::fs::read_to_string(&p).unwrap();
            let mut v: Value = serde_json::from_str(&text).unwrap();
            if v["type"] != KIND {
                continue;
            }
            v.as_object_mut().unwrap().remove("type");
            out.push((p.display().to_string(), parse(&v.to_string()).unwrap()));
        }
        out
    }

    #[test]
    fn every_skin_recipe_parses_and_names_known_ids() {
        let recipes = skin_recipes();
        // Java's BackpackRecipesList: 72 recipes, minus the standard backpack (a plain recipe).
        assert_eq!(recipes.len(), 71);
        for (file, r) in &recipes {
            assert!(TYPES.iter().any(|t| t.id == r.skin), "{file}: unknown skin");
            assert_eq!((r.width, r.height), (3, 3), "{file}");
            let mut has_backpack = false;
            for (items, tags) in &r.ingredients {
                for i in items {
                    assert!(recipe_ingredients::ITEMS.contains(&i.as_str()), "{file}: {i} not listed");
                    has_backpack |= i == BACKPACK;
                }
                for t in tags {
                    assert!(recipe_ingredients::TAGS.contains(&t.as_str()), "{file}: #{t} not listed");
                }
            }
            assert!(has_backpack, "{file}: no backpack ingredient");
        }
    }

    fn grid(rows: &[&str], w: usize, h: usize) -> Vec<Option<char>> {
        // `rows` placed at the top left of a w x h grid; ' ' is empty.
        let mut g = vec![None; w * h];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                if c != ' ' {
                    g[y * w + x] = Some(c);
                }
            }
        }
        g
    }

    fn run(pattern: &Parsed, g: &[Option<char>], w: usize, h: usize) -> bool {
        // An ingredient here is the one char it names.
        let ings: Vec<char> = pattern.ingredients.iter().map(|(i, _)| i[0].chars().next().unwrap()).collect();
        pattern_matches(pattern.width, pattern.height, &pattern.cells, &ings, w, h, g, &|i: &char, s: &char| i == s)
    }

    #[test]
    fn matching_is_shaped_and_mirrored() {
        let p = parse(r#"{"skin":"cow","pattern":["AB ","CC "],"key":{"A":"A","B":"B","C":"C"}}"#).unwrap();
        assert!(run(&p, &grid(&["AB", "CC"], 3, 3), 3, 3));
        assert!(run(&p, &grid(&[" AB", " CC"], 3, 3), 3, 3), "shifted");
        assert!(run(&p, &grid(&["BA", "CC"], 3, 3), 3, 3), "mirrored");
        assert!(!run(&p, &grid(&["AB", "CC", "D"], 3, 3), 3, 3), "extra item outside the pattern");
        assert!(!run(&p, &grid(&["AB", "CD"], 3, 3), 3, 3), "wrong item");
    }

    #[test]
    fn the_cow_recipe_needs_the_backpack_in_the_middle() {
        let p = parse(
            r#"{"skin":"cow","pattern":["BLB","BaB","LML"],"key":{"B":"B","L":"L","M":"M","a":"x"}}"#,
        )
        .unwrap();
        let g = grid(&["BLB", "BxB", "LML"], 3, 3);
        let ings: Vec<char> = p.ingredients.iter().map(|(i, _)| i[0].chars().next().unwrap()).collect();
        assert!(pattern_matches(3, 3, &p.cells, &ings, 3, 3, &g, &|i: &char, s: &char| i == s));
        let g2 = grid(&["BLB", "BBB", "LML"], 3, 3);
        assert!(!pattern_matches(3, 3, &p.cells, &ings, 3, 3, &g2, &|i: &char, s: &char| i == s));
        // a 2x2 player grid can't hold a 3x3 pattern
        assert!(!pattern_matches(3, 3, &p.cells, &ings, 2, 2, &grid(&["BL", "BB"], 2, 2), &|i: &char, s: &char| i == s));
    }
}
