//! Rentabilidad de recetas (crafteo, refinado y cocina) con retorno de recursos.

use crate::arbitrage::{net_sale, sell_quote, Fees, SellMode};
use crate::api::PriceRow;
use crate::data::Recipe;
use chrono::NaiveDateTime;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct CraftParams {
    /// Porcentaje de recursos que se devuelven (15,2 base, 24,8 con bonus de ciudad, 43,5 con enfoque…).
    pub rrr_pct: f64,
    /// Coste fijo de uso de la estación por crafteo, en plata.
    pub station_fee: f64,
    pub fees: Fees,
    pub mode: SellMode,
}

#[derive(Clone, Debug)]
pub struct CraftResult {
    pub item_id: String,
    pub amount: u32,
    pub product_price: u64,
    pub material_cost: f64,
    pub net_cost: f64,
    pub profit: f64,
    pub margin_pct: f64,
}

pub fn evaluate(
    item_id: &str,
    recipe: &Recipe,
    materials: &HashMap<String, u64>,
    product_price: u64,
    sell_city: &str,
    p: &CraftParams,
) -> Option<CraftResult> {
    if product_price == 0 {
        return None;
    }
    let (mut total, mut returnable) = (0.0, 0.0);
    for r in &recipe.resources {
        let cost = *materials.get(&r.id).filter(|&&v| v > 0)? as f64 * r.count as f64;
        total += cost;
        if r.returnable {
            returnable += cost;
        }
    }
    let net_cost = total - returnable * p.rrr_pct / 100.0 + p.station_fee;
    let revenue = net_sale(product_price as f64, &p.fees, p.mode, sell_city) * recipe.amount as f64;
    let profit = revenue - net_cost;
    Some(CraftResult {
        item_id: item_id.to_string(),
        amount: recipe.amount,
        product_price,
        material_cost: total,
        net_cost,
        profit,
        margin_pct: profit / net_cost * 100.0,
    })
}

/// Precios de materiales: el mínimo de venta en `buy_city`, ignorando datos viejos.
pub fn material_prices(rows: &[PriceRow], buy_city: &str, max_age_h: f64, now: NaiveDateTime) -> HashMap<String, u64> {
    rows.iter()
        .filter(|r| r.city == buy_city && r.sell_price_min > 0)
        .filter(|r| crate::arbitrage::age_hours(&r.sell_price_min_date, now).is_some_and(|a| a <= max_age_h))
        .map(|r| (r.item_id.clone(), r.sell_price_min))
        .collect()
}

/// Calcula todos los `items` y devuelve los rentables primero.
pub fn evaluate_all(
    items: &[(String, Recipe)],
    rows: &[PriceRow],
    buy_city: &str,
    sell_city: &str,
    max_age_h: f64,
    now: NaiveDateTime,
    p: &CraftParams,
) -> Vec<CraftResult> {
    let mats = material_prices(rows, buy_city, max_age_h, now);
    let mut out: Vec<CraftResult> = items
        .iter()
        .filter_map(|(id, rec)| {
            let price = rows
                .iter()
                .find(|r| r.item_id == *id && r.city == sell_city)
                .and_then(|r| sell_quote(r, p.mode, now))
                .filter(|q| q.1 <= max_age_h)?
                .0;
            evaluate(id, rec, &mats, price, sell_city, p)
        })
        .collect();
    out.sort_by(|a, b| b.profit.total_cmp(&a.profit));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Res;

    fn recipe(res: &[(&str, u32, bool)], amount: u32) -> Recipe {
        Recipe { amount, resources: res.iter().map(|(i, c, r)| Res { id: i.to_string(), count: *c, returnable: *r }).collect() }
    }

    fn params(rrr: f64) -> CraftParams {
        CraftParams { rrr_pct: rrr, station_fee: 0.0, fees: Fees::new(true), mode: SellMode::Instant }
    }

    #[test]
    fn return_rate_reduces_cost() {
        let rec = recipe(&[("T4_ORE", 2, true), ("T3_METALBAR", 1, true)], 1);
        let mats = HashMap::from([("T4_ORE".to_string(), 100), ("T3_METALBAR".to_string(), 400)]);
        let r = evaluate("T4_METALBAR", &rec, &mats, 1000, "Caerleon", &params(24.8)).unwrap();
        assert_eq!(r.material_cost, 600.0);
        assert!((r.net_cost - 600.0 * (1.0 - 0.248)).abs() < 1e-9);
        assert!((r.profit - (960.0 - r.net_cost)).abs() < 1e-9);
    }

    #[test]
    fn non_returnable_resources_are_always_paid() {
        let rec = recipe(&[("T4_METALBAR", 16, true), ("ARTIFACT", 1, false)], 1);
        let mats = HashMap::from([("T4_METALBAR".to_string(), 100), ("ARTIFACT".to_string(), 1000)]);
        let r = evaluate("X", &rec, &mats, 10_000, "Caerleon", &params(50.0)).unwrap();
        assert!((r.net_cost - (1600.0 * 0.5 + 1000.0)).abs() < 1e-9);
    }

    #[test]
    fn missing_price_or_free_product_gives_none() {
        let rec = recipe(&[("A", 1, true)], 1);
        assert!(evaluate("X", &rec, &HashMap::new(), 100, "Caerleon", &params(0.0)).is_none());
        assert!(evaluate("X", &rec, &HashMap::from([("A".to_string(), 5)]), 0, "Caerleon", &params(0.0)).is_none());
    }

    #[test]
    fn amount_crafted_multiplies_revenue_and_station_fee_is_added() {
        let rec = recipe(&[("A", 1, true)], 10);
        let mats = HashMap::from([("A".to_string(), 100)]);
        let p = CraftParams { station_fee: 50.0, ..params(0.0) };
        let r = evaluate("X", &rec, &mats, 20, "Caerleon", &p).unwrap();
        assert_eq!(r.net_cost, 150.0);
        assert!((r.profit - (20.0 * 0.96 * 10.0 - 150.0)).abs() < 1e-9);
    }
}
