//! Lógica de precios: impuestos, antigüedad de datos y búsqueda de arbitraje entre ciudades.

use crate::api::{PriceRow, BLACK_MARKET};
use chrono::NaiveDateTime;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SellMode {
    /// Poner una orden de venta: paga impuesto y tarifa de listado.
    Order,
    /// Vender al instante a la mayor orden de compra: solo impuesto.
    Instant,
}

#[derive(Clone, Copy, Debug)]
pub struct Fees {
    pub tax_pct: f64,
    pub setup_pct: f64,
}

impl Fees {
    pub fn new(premium: bool) -> Self {
        Fees { tax_pct: if premium { 4.0 } else { 8.0 }, setup_pct: 2.5 }
    }
}

pub fn parse_date(s: &str) -> Option<NaiveDateTime> {
    if s.is_empty() || s.starts_with("0001") {
        return None;
    }
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f").ok()
}

pub fn age_hours(date: &str, now: NaiveDateTime) -> Option<f64> {
    parse_date(date).map(|d| (now - d).num_seconds() as f64 / 3600.0)
}

/// Lo que queda de `price` tras impuestos. El Black Market solo compra al instante.
pub fn net_sale(price: f64, fees: &Fees, mode: SellMode, city: &str) -> f64 {
    let setup = if mode == SellMode::Order && city != BLACK_MARKET { fees.setup_pct } else { 0.0 };
    price * (1.0 - (fees.tax_pct + setup) / 100.0)
}

/// Precio y antigüedad (h) al comprar en esta ciudad. El Black Market no vende.
pub fn buy_quote(r: &PriceRow, now: NaiveDateTime) -> Option<(u64, f64)> {
    if r.city == BLACK_MARKET || r.sell_price_min == 0 {
        return None;
    }
    Some((r.sell_price_min, age_hours(&r.sell_price_min_date, now)?))
}

/// Precio y antigüedad (h) al vender en esta ciudad según el modo.
pub fn sell_quote(r: &PriceRow, mode: SellMode, now: NaiveDateTime) -> Option<(u64, f64)> {
    if mode == SellMode::Instant || r.city == BLACK_MARKET {
        (r.buy_price_max > 0).then_some(())?;
        Some((r.buy_price_max, age_hours(&r.buy_price_max_date, now)?))
    } else {
        (r.sell_price_min > 0).then_some(())?;
        Some((r.sell_price_min, age_hours(&r.sell_price_min_date, now)?))
    }
}

#[derive(Clone, Debug)]
pub struct Opportunity {
    pub item_id: String,
    pub buy_city: String,
    pub buy_price: u64,
    pub sell_city: String,
    pub sell_price: u64,
    pub profit: f64,
    pub margin_pct: f64,
    pub oldest_age_h: f64,
}

pub fn find(rows: &[PriceRow], fees: &Fees, mode: SellMode, max_age_h: f64, now: NaiveDateTime, min_profit: f64) -> Vec<Opportunity> {
    let mut by_item: HashMap<&str, Vec<&PriceRow>> = HashMap::new();
    for r in rows {
        by_item.entry(&r.item_id).or_default().push(r);
    }
    let mut out = Vec::new();
    for (item, rs) in by_item {
        let mut best: Option<Opportunity> = None;
        for b in &rs {
            let Some((bp, ba)) = buy_quote(b, now).filter(|q| q.1 <= max_age_h) else { continue };
            for s in &rs {
                if s.city == b.city {
                    continue;
                }
                let Some((sp, sa)) = sell_quote(s, mode, now).filter(|q| q.1 <= max_age_h) else { continue };
                let profit = net_sale(sp as f64, fees, mode, &s.city) - bp as f64;
                if profit >= min_profit && best.as_ref().is_none_or(|o| profit > o.profit) {
                    best = Some(Opportunity {
                        item_id: item.to_string(),
                        buy_city: b.city.clone(),
                        buy_price: bp,
                        sell_city: s.city.clone(),
                        sell_price: sp,
                        profit,
                        margin_pct: profit / bp as f64 * 100.0,
                        oldest_age_h: ba.max(sa),
                    });
                }
            }
        }
        out.extend(best);
    }
    out.sort_by(|a, b| b.profit.total_cmp(&a.profit));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> NaiveDateTime {
        parse_date("2026-12-19T12:00:00").unwrap()
    }

    fn row(city: &str, sell: u64, buy_max: u64, date: &str) -> PriceRow {
        PriceRow {
            item_id: "T4_BAG".into(),
            city: city.into(),
            sell_price_min: sell,
            sell_price_min_date: date.into(),
            buy_price_max: buy_max,
            buy_price_max_date: date.into(),
        }
    }

    #[test]
    fn taxes_depend_on_premium_and_mode() {
        let p = Fees::new(true);
        assert!((net_sale(1000.0, &p, SellMode::Instant, "Caerleon") - 960.0).abs() < 1e-9);
        assert!((net_sale(1000.0, &p, SellMode::Order, "Caerleon") - 935.0).abs() < 1e-9);
        assert!((net_sale(1000.0, &Fees::new(false), SellMode::Instant, "Caerleon") - 920.0).abs() < 1e-9);
        // El Black Market no cobra tarifa de listado
        assert!((net_sale(1000.0, &p, SellMode::Order, BLACK_MARKET) - 960.0).abs() < 1e-9);
    }

    #[test]
    fn best_pair_is_found() {
        let rows = vec![
            row("Lymhurst", 1000, 0, "2026-12-19T10:00:00"),
            row("Caerleon", 1600, 0, "2026-12-19T11:00:00"),
            row("Martlock", 1300, 0, "2026-12-19T11:00:00"),
        ];
        let o = find(&rows, &Fees::new(true), SellMode::Order, 24.0, now(), 0.0);
        assert_eq!(o.len(), 1);
        assert_eq!((o[0].buy_city.as_str(), o[0].sell_city.as_str()), ("Lymhurst", "Caerleon"));
        assert!((o[0].profit - (1600.0 * 0.935 - 1000.0)).abs() < 1e-6);
        assert!((o[0].oldest_age_h - 2.0).abs() < 1e-6);
    }

    #[test]
    fn stale_prices_are_ignored() {
        let rows = vec![row("Lymhurst", 1000, 0, "2026-12-10T10:00:00"), row("Caerleon", 1600, 0, "2026-12-19T11:00:00")];
        assert!(find(&rows, &Fees::new(true), SellMode::Order, 24.0, now(), 0.0).is_empty());
    }

    #[test]
    fn black_market_only_buys_and_never_sells() {
        let rows = vec![row("Lymhurst", 1000, 0, "2026-12-19T10:00:00"), row(BLACK_MARKET, 0, 1500, "2026-12-19T10:00:00")];
        let o = find(&rows, &Fees::new(true), SellMode::Order, 24.0, now(), 0.0);
        assert_eq!(o[0].sell_city, BLACK_MARKET);
        assert!((o[0].profit - (1500.0 * 0.96 - 1000.0)).abs() < 1e-6);
        // Y nunca se compra allí
        let rows = vec![row(BLACK_MARKET, 900, 1500, "2026-12-19T10:00:00"), row("Lymhurst", 0, 100, "2026-12-19T10:00:00")];
        assert!(find(&rows, &Fees::new(true), SellMode::Instant, 24.0, now(), -1e9).is_empty());
    }

    #[test]
    fn missing_dates_and_zero_prices_do_not_count() {
        assert!(parse_date("0001-01-01T00:00:00").is_none());
        let rows = vec![row("Lymhurst", 0, 0, "0001-01-01T00:00:00"), row("Caerleon", 1600, 0, "2026-12-19T11:00:00")];
        assert!(find(&rows, &Fees::new(true), SellMode::Order, 24.0, now(), 0.0).is_empty());
    }
}
