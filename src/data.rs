//! Datos estáticos del juego: nombres (items.txt) y recetas (items.json) de ao-bin-dumps.
//! Se descargan una vez y se guardan en %APPDATA%\AlbionCompanion durante 7 días.

use crate::api::agent;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const NAMES_URL: &str = "https://raw.githubusercontent.com/ao-data/ao-bin-dumps/master/formatted/items.txt";
const ITEMS_URL: &str = "https://raw.githubusercontent.com/ao-data/ao-bin-dumps/master/items.json";
const CACHE_DAYS: u64 = 7;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Res {
    pub id: String,
    pub count: u32,
    /// Los artefactos y similares (`maxreturnamount` = 0) no devuelven recursos.
    pub returnable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recipe {
    pub amount: u32,
    pub resources: Vec<Res>,
}

pub struct Db {
    pub names: HashMap<String, String>,
    pub recipes: HashMap<String, Recipe>,
}

impl Db {
    pub fn name(&self, id: &str) -> String {
        if let Some(n) = self.names.get(id) {
            return format!("{n} ({id})");
        }
        // Encantados sin nombre propio: nombre base + ".n"
        if let Some((base, lvl)) = id.split_once('@') {
            if let Some(n) = self.names.get(base) {
                return format!("{n} .{lvl} ({id})");
            }
        }
        id.to_string()
    }

    pub fn matches(&self, id: &str, filter: &str) -> bool {
        let f = filter.trim().to_lowercase();
        f.is_empty() || id.to_lowercase().contains(&f) || self.names.get(id).is_some_and(|n| n.to_lowercase().contains(&f))
    }
}

/// Tier de un id tipo `T4_BAG`; `None` si no empieza por T<n>_.
pub fn tier_of(id: &str) -> Option<u8> {
    let rest = id.strip_prefix('T')?;
    let (n, _) = rest.split_once('_')?;
    n.parse().ok()
}

/// Ranura de equipamiento de un ítem base (`T4_MAIN_SWORD` → "arma"); `None` si no es equipo crafteable.
pub fn equipment_slot(id: &str) -> Option<&'static str> {
    if id.contains('@') || ["_LEVEL", "ARTEFACT", "JOURNAL", "SKIN", "TROPHY", "UNIQUE_"].iter().any(|x| id.contains(x)) {
        return None;
    }
    let (_, rest) = id.strip_prefix('T')?.split_once('_')?;
    if rest.starts_with("2H_TOOL_") {
        Some("herramienta")
    } else if rest.starts_with("MAIN_") || rest.starts_with("2H_") {
        Some("arma")
    } else if rest.starts_with("OFF_") {
        Some("secundaria")
    } else if rest.starts_with("HEAD_") {
        Some("cabeza")
    } else if rest.starts_with("ARMOR_") {
        Some("pechera")
    } else if rest.starts_with("SHOES_") {
        Some("botas")
    } else if rest.starts_with("CAPE") {
        Some("capa")
    } else if rest.starts_with("BAG") {
        Some("mochila")
    } else {
        None
    }
}

pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("AlbionCompanion");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn is_fresh(p: &Path) -> bool {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|e| e.as_secs() < CACHE_DAYS * 86400)
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let resp = agent(180).get(url).call().map_err(|e| format!("No se pudo descargar {url}: {e}"))?;
    let mut buf = Vec::new();
    resp.into_reader().read_to_end(&mut buf).map_err(|e| format!("Descarga interrumpida: {e}"))?;
    Ok(buf)
}

pub fn parse_names(text: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for line in text.lines() {
        let mut p = line.splitn(3, ':');
        let (_, Some(id), Some(name)) = (p.next(), p.next(), p.next()) else { continue };
        let (id, name) = (id.trim(), name.trim());
        if !id.is_empty() && !name.is_empty() {
            m.insert(id.to_string(), name.to_string());
        }
    }
    m
}

fn num(v: Option<&Value>, default: u32) -> u32 {
    v.and_then(|x| x.as_str().map(str::to_owned).or_else(|| x.as_u64().map(|n| n.to_string())))
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// Toma la primera receta de `craftingrequirements` (la estándar, sin fichas de facción).
fn parse_recipe(cr: &Value) -> Option<Recipe> {
    let first = match cr {
        Value::Array(a) => a.first()?,
        o => o,
    };
    let list: Vec<&Value> = match first.get("craftresource")? {
        Value::Array(a) => a.iter().collect(),
        o => vec![o],
    };
    let mut resources = Vec::new();
    for r in list {
        let mut id = r.get("@uniquename")?.as_str()?.to_string();
        let lvl = num(r.get("@enchantmentlevel"), 0);
        if lvl > 0 && !id.contains('@') {
            id = format!("{id}@{lvl}");
        }
        let count = num(r.get("@count"), 1);
        let returnable = r.get("@maxreturnamount").and_then(Value::as_str) != Some("0");
        resources.push(Res { id, count, returnable });
    }
    if resources.is_empty() {
        return None;
    }
    Some(Recipe { amount: num(first.get("@amountcrafted"), 1).max(1), resources })
}

fn walk(v: &Value, out: &mut HashMap<String, Recipe>) {
    match v {
        Value::Object(m) => {
            if let Some(Value::String(id)) = m.get("@uniquename") {
                if let Some(r) = m.get("craftingrequirements").and_then(parse_recipe) {
                    // Recursos encantados (`T4_PLANKS_LEVEL2`) se cotizan como `T4_PLANKS_LEVEL2@2`.
                    let lvl = num(m.get("@enchantmentlevel"), 0);
                    let key = if lvl > 0 && !id.contains('@') { format!("{id}@{lvl}") } else { id.clone() };
                    out.entry(key).or_insert(r);
                }
                // Variantes encantadas: `id@nivel`, con materiales `X_LEVELn@n`.
                let ench = m.get("enchantments").and_then(|e| e.get("enchantment"));
                let list: Vec<&Value> = match ench {
                    Some(Value::Array(a)) => a.iter().collect(),
                    Some(o) => vec![o],
                    None => vec![],
                };
                for e in list {
                    let lvl = num(e.get("@enchantmentlevel"), 0);
                    if lvl == 0 {
                        continue;
                    }
                    if let Some(r) = e.get("craftingrequirements").and_then(parse_recipe) {
                        out.entry(format!("{id}@{lvl}")).or_insert(r);
                    }
                }
            }
            for (k, x) in m {
                if k != "enchantments" {
                    walk(x, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
        _ => {}
    }
}

pub fn parse_recipes(bytes: &[u8]) -> Result<HashMap<String, Recipe>, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let v: Value = serde_json::from_slice(bytes).map_err(|e| format!("items.json inválido: {e}"))?;
    let mut out = HashMap::new();
    walk(&v, &mut out);
    Ok(out)
}

fn with_cache(path: &Path, url: &str, force: bool) -> Result<Vec<u8>, String> {
    if !force && is_fresh(path) {
        if let Ok(b) = std::fs::read(path) {
            return Ok(b);
        }
    }
    match download(url) {
        Ok(b) => {
            let _ = std::fs::write(path, &b);
            Ok(b)
        }
        Err(e) => std::fs::read(path).map_err(|_| e),
    }
}

pub fn load(force: bool) -> Result<Arc<Db>, String> {
    let dir = cache_dir();
    let names = parse_names(&String::from_utf8_lossy(&with_cache(&dir.join("items.txt"), NAMES_URL, force)?));

    let rec_path = dir.join("recipes_v3.json");
    let cached: Option<HashMap<String, Recipe>> = (!force && is_fresh(&rec_path))
        .then(|| std::fs::read(&rec_path).ok())
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let recipes = match cached {
        Some(r) => r,
        None => {
            let r = parse_recipes(&download(ITEMS_URL)?)?;
            if let Ok(s) = serde_json::to_vec(&r) {
                let _ = std::fs::write(&rec_path, s);
            }
            r
        }
    };
    Ok(Arc::new(Db { names, recipes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_parsed() {
        let m = parse_names("   2: T3_2H_TOOL_TRACKING     : Journeyman's Tracking Toolkit\n 300: SIN_NOMBRE   \n");
        assert_eq!(m.get("T3_2H_TOOL_TRACKING").unwrap(), "Journeyman's Tracking Toolkit");
        assert!(!m.contains_key("SIN_NOMBRE"));
    }

    #[test]
    fn first_recipe_is_used_and_artifacts_do_not_return() {
        let json = br#"{"items":{"weapon":[{"@uniquename":"T4_MAIN_X","craftingrequirements":{"@silver":"0","craftresource":[
            {"@uniquename":"T4_METALBAR","@count":"16"},{"@uniquename":"ART","@count":"1","@maxreturnamount":"0"}]}},
            {"@uniquename":"T6_METALBAR","craftingrequirements":[
            {"@amountcrafted":"1","craftresource":[{"@uniquename":"T6_ORE","@count":"4"},{"@uniquename":"T5_METALBAR","@count":"1"}]},
            {"craftresource":[{"@uniquename":"TOKEN","@count":"1"}]}]}]}}"#;
        let r = parse_recipes(json).unwrap();
        let sword = &r["T4_MAIN_X"];
        assert_eq!(sword.resources.len(), 2);
        assert!(sword.resources[0].returnable && !sword.resources[1].returnable);
        let bar = &r["T6_METALBAR"];
        assert_eq!(bar.resources[0].count, 4);
        assert_eq!(bar.resources.len(), 2);
    }

    #[test]
    fn tier_is_read_from_id() {
        assert_eq!(tier_of("T4_BAG"), Some(4));
        assert_eq!(tier_of("UNIQUE_HIDEOUT"), None);
    }

    #[test]
    fn equipment_slots() {
        assert_eq!(equipment_slot("T4_MAIN_SWORD"), Some("arma"));
        assert_eq!(equipment_slot("T6_2H_CLAYMORE"), Some("arma"));
        assert_eq!(equipment_slot("T4_2H_TOOL_PICK"), Some("herramienta"));
        assert_eq!(equipment_slot("T5_ARMOR_PLATE_SET1"), Some("pechera"));
        assert_eq!(equipment_slot("T5_SHOES_LEATHER_SET2"), Some("botas"));
        assert_eq!(equipment_slot("T4_BAG"), Some("mochila"));
        assert_eq!(equipment_slot("T4_MAIN_SWORD@1"), None);
        assert_eq!(equipment_slot("T4_PLANKS"), None);
        assert_eq!(equipment_slot("T4_ARTEFACT_MAIN_SWORD"), None);
    }

    #[test]
    fn enchanted_refined_resource_is_keyed_with_level() {
        let json = br#"{"items":{"x":{"@uniquename":"T4_PLANKS_LEVEL2","@enchantmentlevel":"2","craftingrequirements":[{"craftresource":[{"@uniquename":"T4_WOOD_LEVEL2","@enchantmentlevel":"2","@count":"2"}]}]}}}"#;
        let r = parse_recipes(json).unwrap();
        assert_eq!(r["T4_PLANKS_LEVEL2@2"].resources[0].id, "T4_WOOD_LEVEL2@2");
    }

    #[test]
    fn enchanted_recipes_use_price_ids() {
        let json = br#"{"items":{"weapon":{"@uniquename":"T4_MAIN_SWORD","craftingrequirements":{"craftresource":[{"@uniquename":"T4_METALBAR","@count":"16"}]},
          "enchantments":{"enchantment":[{"@enchantmentlevel":"1","craftingrequirements":{"craftresource":[{"@uniquename":"T4_METALBAR_LEVEL1","@enchantmentlevel":"1","@count":"16"}]}}]}}}}"#;
        let r = parse_recipes(json).unwrap();
        assert_eq!(r["T4_MAIN_SWORD"].resources[0].id, "T4_METALBAR");
        assert_eq!(r["T4_MAIN_SWORD@1"].resources[0].id, "T4_METALBAR_LEVEL1@1");
    }
}
