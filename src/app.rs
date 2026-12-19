//! Interfaz egui: barra superior y pestañas Precios, Calculadora y PvP.

use crate::api::{self, Event, PriceRow, SearchResult, Server, BLACK_MARKET, CITIES};
use crate::arbitrage::{self, Fees, SellMode};
use crate::crafting::{self, CraftParams, CraftResult};
use crate::data::{self, Db, Recipe};
use crate::job::Job;
use serde::{Deserialize, Serialize};
use chrono::{NaiveDateTime, Utc};
use eframe::egui::{self, Color32, RichText};
use std::sync::Arc;

const QUALITIES: [&str; 5] = ["Normal", "Bueno", "Sobresaliente", "Excelente", "Obra maestra"];
const MAX_ROWS: usize = 300;

fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}

/// 1234567.0 -> "1.234.567"
fn silver(v: f64) -> String {
    let n = v.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    out
}

fn good(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(110, 210, 150) } else { Color32::from_rgb(20, 120, 70) }
}

fn bad(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(240, 120, 120) } else { Color32::from_rgb(190, 40, 50) }
}

fn profit_text(ui: &egui::Ui, v: f64) -> RichText {
    RichText::new(silver(v)).color(if v >= 0.0 { good(ui) } else { bad(ui) })
}

/// Tema propio: papel cálido con acento índigo (claro) o grafito con violeta (oscuro).
fn apply_theme(ctx: &egui::Context, dark: bool) {
    let (accent, panel, extreme, faint, idle, hover) = if dark {
        (
            Color32::from_rgb(124, 131, 255),
            Color32::from_rgb(20, 22, 27),
            Color32::from_rgb(14, 16, 20),
            Color32::from_rgb(27, 30, 37),
            Color32::from_rgb(37, 41, 50),
            Color32::from_rgb(49, 54, 67),
        )
    } else {
        (
            Color32::from_rgb(79, 70, 229),
            Color32::from_rgb(247, 245, 240),
            Color32::WHITE,
            Color32::from_rgb(239, 236, 228),
            Color32::from_rgb(233, 229, 218),
            Color32::from_rgb(221, 216, 201),
        )
    };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = panel;
    v.window_fill = panel;
    v.extreme_bg_color = extreme;
    v.faint_bg_color = faint;
    v.hyperlink_color = accent;
    v.selection.bg_fill = accent;
    v.selection.stroke = egui::Stroke::new(1.0_f32, Color32::WHITE);
    let r = egui::CornerRadius::same(7);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.inactive.bg_fill = idle;
    v.widgets.inactive.weak_bg_fill = idle;
    v.widgets.hovered.bg_fill = hover;
    v.widgets.hovered.weak_bg_fill = hover;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, accent);
    v.widgets.active.bg_fill = accent;
    v.widgets.active.weak_bg_fill = accent;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 5.0);
        s.spacing.interact_size.y = 26.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(20.0));
    });
}

fn is_enchant(id: &str, lvl: u8) -> bool {
    if lvl == 0 {
        !id.contains('@')
    } else {
        id.ends_with(&format!("@{lvl}"))
    }
}

fn enchant_combo(ui: &mut egui::Ui, id: &str, lvl: &mut u8) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if *lvl == 0 { "Base".to_string() } else { format!(".{lvl}") })
        .width(70.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(lvl, 0, "Base");
            for l in 1..=4u8 {
                ui.selectable_value(lvl, l, format!(".{l}"));
            }
        });
}

fn age_text(h: f64) -> String {
    if h < 1.0 {
        format!("{:.0} min", (h * 60.0).max(0.0))
    } else {
        format!("{h:.1} h")
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Prices,
    Calc,
    Pvp,
}

#[derive(Clone, Copy, PartialEq)]
enum CalcMode {
    Refining,
    Cooking,
    Equipment,
    Search,
}

const REFINES: [(&str, &str); 5] = [
    ("PLANKS", "Tablones"),
    ("METALBAR", "Barras de metal"),
    ("LEATHER", "Cuero"),
    ("CLOTH", "Tela"),
    ("STONEBLOCK", "Bloques de piedra"),
];

const SLOTS: [(&str, &str); 9] = [
    ("", "Todo el equipo"),
    ("arma", "Armas"),
    ("secundaria", "Mano secundaria"),
    ("cabeza", "Cabeza"),
    ("pechera", "Pechera"),
    ("botas", "Botas"),
    ("capa", "Capas"),
    ("mochila", "Mochilas"),
    ("herramienta", "Herramientas"),
];

fn tier_combo(ui: &mut egui::Ui, id: &str, tier: &mut u8) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if *tier == 0 { "Todos".to_string() } else { format!("T{tier}") })
        .width(70.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(tier, 0, "Todos");
            for t in 2..=8u8 {
                ui.selectable_value(tier, t, format!("T{t}"));
            }
        });
}

fn city_combo(ui: &mut egui::Ui, id: &str, city: &mut String, with_bm: bool) {
    egui::ComboBox::from_id_salt(id).selected_text(city.clone()).show_ui(ui, |ui| {
        for c in CITIES.iter().filter(|c| with_bm || **c != BLACK_MARKET) {
            ui.selectable_value(city, c.to_string(), *c);
        }
    });
}

fn mode_radio(ui: &mut egui::Ui, mode: &mut SellMode) {
    ui.radio_value(mode, SellMode::Order, "Orden de venta")
        .on_hover_text("Pones tu orden: pagas impuesto + 2,5 % de listado y esperas al comprador.");
    ui.radio_value(mode, SellMode::Instant, "Instantáneo")
        .on_hover_text("Vendes a la mayor orden de compra existente: solo impuesto.");
}

// ───────────────────────── Precios ─────────────────────────

struct PricesTab {
    filter: String,
    tier: u8,
    enchant: u8,
    quality: u8,
    max_items: usize,
    min_profit: f64,
    mode: SellMode,
    job: Job<Vec<PriceRow>>,
    rows: Vec<PriceRow>,
    fetched: Option<(NaiveDateTime, usize, bool)>,
    error: Option<String>,
}

impl PricesTab {
    fn new() -> Self {
        PricesTab {
            filter: String::new(),
            tier: 4,
            enchant: 0,
            quality: 1,
            max_items: 200,
            min_profit: 1000.0,
            mode: SellMode::Instant,
            job: Job::new(),
            rows: Vec::new(),
            fetched: None,
            error: None,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, db: &Option<Arc<Db>>, server: Server, fees: Fees, max_age: f64) {
        if let Some(r) = self.job.take() {
            match r {
                Ok(rows) => {
                    self.rows = rows;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        let Some(db) = db else {
            ui.label("Esperando los datos de ítems…");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Filtro:");
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("p. ej. bag, sword, cape").desired_width(160.0));
            ui.label("Tier:");
            tier_combo(ui, "prices_tier", &mut self.tier);
            ui.label("Encantamiento:");
            enchant_combo(ui, "prices_ench", &mut self.enchant);
            ui.label("Calidad:");
            egui::ComboBox::from_id_salt("prices_q").selected_text(QUALITIES[self.quality as usize - 1]).show_ui(ui, |ui| {
                for (i, q) in QUALITIES.iter().enumerate() {
                    ui.selectable_value(&mut self.quality, i as u8 + 1, *q);
                }
            });
            ui.label("Máx. ítems:");
            ui.add(egui::DragValue::new(&mut self.max_items).range(10..=1000).speed(5));
            ui.label("Ganancia mín.:");
            ui.add(egui::DragValue::new(&mut self.min_profit).range(0.0..=10_000_000.0).speed(100));
        });
        ui.horizontal_wrapped(|ui| {
            mode_radio(ui, &mut self.mode);
            ui.separator();
            let busy = self.job.busy();
            if ui.add_enabled(!busy, egui::Button::new("Buscar oportunidades")).clicked() {
                self.search(ctx, db, server);
            }
            if busy {
                ui.spinner();
                ui.label("Consultando precios…");
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(bad(ui), e);
        }
        if let Some((t, n, truncated)) = &self.fetched {
            let mut s = format!("{} ítems consultados a las {} UTC", n, t.format("%H:%M:%S"));
            if *truncated {
                s.push_str(" (recortado al máximo; afina el filtro)");
            }
            ui.label(RichText::new(s).weak());
        }
        ui.separator();

        let opps = arbitrage::find(&self.rows, &fees, self.mode, max_age, now(), self.min_profit);
        if self.fetched.is_some() && opps.is_empty() && !self.job.busy() {
            ui.label("Sin oportunidades con estos filtros (prueba subir la antigüedad máxima o bajar la ganancia mínima).");
        }
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            if opps.is_empty() {
                return;
            }
            egui::Grid::new("opps").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["Ítem", "Comprar en", "Precio", "Vender en", "Precio", "Ganancia", "Margen", "Datos"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for o in opps.iter().take(MAX_ROWS) {
                    ui.label(db.name(&o.item_id));
                    ui.label(&o.buy_city);
                    ui.label(silver(o.buy_price as f64));
                    ui.label(&o.sell_city);
                    ui.label(silver(o.sell_price as f64));
                    ui.label(profit_text(ui, o.profit));
                    ui.label(format!("{:.1} %", o.margin_pct));
                    ui.label(age_text(o.oldest_age_h));
                    ui.end_row();
                }
            });
            if opps.len() > MAX_ROWS {
                ui.label(RichText::new(format!("Mostrando las {MAX_ROWS} mejores de {}.", opps.len())).weak());
            }
        });
    }

    fn search(&mut self, ctx: &egui::Context, db: &Db, server: Server) {
        if self.filter.trim().is_empty() && self.tier == 0 {
            self.error = Some("Escribe un filtro o elige un tier.".into());
            return;
        }
        let lvl = self.enchant;
        let pool: Box<dyn Iterator<Item = &String> + '_> =
            if lvl == 0 { Box::new(db.names.keys()) } else { Box::new(db.recipes.keys()) };
        let mut ids: Vec<String> = pool
            .filter(|id| is_enchant(id, lvl) && data::tier_of(id).is_some_and(|t| self.tier == 0 || t == self.tier))
            .filter(|id| db.matches(id, &self.filter))
            .cloned()
            .collect();
        ids.sort();
        let truncated = ids.len() > self.max_items;
        ids.truncate(self.max_items);
        if ids.is_empty() {
            self.error = Some("Ningún ítem coincide con el filtro.".into());
            return;
        }
        self.error = None;
        self.fetched = Some((now(), ids.len(), truncated));
        let q = self.quality;
        self.job.start(ctx, move || api::fetch_prices(server, &ids, &CITIES, q));
    }
}

// ───────────────────────── Calculadora ─────────────────────────

struct CalcTab {
    mode: CalcMode,
    refine_kind: usize,
    slot: usize,
    only_profit: bool,
    by_margin: bool,
    enchant: u8,
    filter: String,
    tier: u8,
    buy_city: String,
    sell_city: String,
    rrr: f64,
    station_fee: f64,
    sell_mode: SellMode,
    job: Job<Vec<PriceRow>>,
    rows: Vec<PriceRow>,
    items: Vec<(String, Recipe)>,
    fetched: Option<NaiveDateTime>,
    error: Option<String>,
}

impl CalcTab {
    fn new() -> Self {
        CalcTab {
            mode: CalcMode::Refining,
            refine_kind: 0,
            slot: 0,
            only_profit: true,
            by_margin: false,
            enchant: 0,
            filter: String::new(),
            tier: 0,
            buy_city: "Caerleon".into(),
            sell_city: "Caerleon".into(),
            rrr: 15.2,
            station_fee: 0.0,
            sell_mode: SellMode::Order,
            job: Job::new(),
            rows: Vec::new(),
            items: Vec::new(),
            fetched: None,
            error: None,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, db: &Option<Arc<Db>>, server: Server, fees: Fees, max_age: f64) {
        if let Some(r) = self.job.take() {
            match r {
                Ok(rows) => {
                    self.rows = rows;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        let Some(db) = db else {
            ui.label("Esperando los datos de ítems…");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Modo:");
            ui.selectable_value(&mut self.mode, CalcMode::Refining, "Refinado");
            ui.selectable_value(&mut self.mode, CalcMode::Cooking, "Cocina");
            ui.selectable_value(&mut self.mode, CalcMode::Equipment, "Equipamiento");
            ui.selectable_value(&mut self.mode, CalcMode::Search, "Búsqueda");
            ui.separator();
            match self.mode {
                CalcMode::Refining => {
                    egui::ComboBox::from_id_salt("refine_kind").selected_text(REFINES[self.refine_kind].1).show_ui(ui, |ui| {
                        for (i, (_, label)) in REFINES.iter().enumerate() {
                            ui.selectable_value(&mut self.refine_kind, i, *label);
                        }
                    });
                    ui.label("(T2–T8)");
                    ui.label("Encantamiento:");
                    enchant_combo(ui, "refine_ench", &mut self.enchant);
                }
                CalcMode::Cooking | CalcMode::Equipment | CalcMode::Search => {
                    if self.mode == CalcMode::Equipment {
                        egui::ComboBox::from_id_salt("equip_slot").selected_text(SLOTS[self.slot].1).show_ui(ui, |ui| {
                            for (i, (_, label)) in SLOTS.iter().enumerate() {
                                ui.selectable_value(&mut self.slot, i, *label);
                            }
                        });
                    }
                    ui.label("Filtro:");
                    ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("nombre o id").desired_width(150.0));
                    ui.label("Tier:");
                    tier_combo(ui, "calc_tier", &mut self.tier);
                    if self.mode != CalcMode::Cooking {
                        ui.label("Encantamiento:");
                        enchant_combo(ui, "calc_ench", &mut self.enchant);
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Comprar materiales en:");
            city_combo(ui, "calc_buy", &mut self.buy_city, false);
            ui.label("Vender en:");
            city_combo(ui, "calc_sell", &mut self.sell_city, true);
            ui.label("RRR %:");
            ui.add(egui::DragValue::new(&mut self.rrr).range(0.0..=90.0).speed(0.1).fixed_decimals(1));
            for (label, v) in [("Base 15,2", 15.2), ("Ciudad 24,8", 24.8), ("Enfoque 43,5", 43.5)] {
                if ui.small_button(label).clicked() {
                    self.rrr = v;
                }
            }
            ui.label("Tarifa estación:");
            ui.add(egui::DragValue::new(&mut self.station_fee).range(0.0..=10_000_000.0).speed(10))
                .on_hover_text("Coste fijo de plata por crafteo (uso de la estación).");
        });
        ui.horizontal_wrapped(|ui| {
            mode_radio(ui, &mut self.sell_mode);
            ui.separator();
            ui.checkbox(&mut self.only_profit, "Solo rentables");
            ui.label("Ordenar por:");
            ui.selectable_value(&mut self.by_margin, false, "Beneficio");
            ui.selectable_value(&mut self.by_margin, true, "Margen");
            ui.separator();
            let busy = self.job.busy();
            if ui.add_enabled(!busy, egui::Button::new("Calcular")).clicked() {
                self.calculate(ctx, db, server);
            }
            if busy {
                ui.spinner();
                ui.label("Consultando precios…");
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(bad(ui), e);
        }
        if let Some(t) = &self.fetched {
            ui.label(RichText::new(format!("Precios consultados a las {} UTC · {} recetas", t.format("%H:%M:%S"), self.items.len())).weak());
        }
        ui.separator();

        let p = CraftParams { rrr_pct: self.rrr, station_fee: self.station_fee, fees, mode: self.sell_mode };
        let mut results: Vec<CraftResult> = if self.fetched.is_some() {
            crafting::evaluate_all(&self.items, &self.rows, &self.buy_city, &self.sell_city, max_age, now(), &p)
        } else {
            Vec::new()
        };
        if self.only_profit {
            results.retain(|r| r.profit > 0.0);
        }
        if self.by_margin {
            results.sort_by(|a, b| b.margin_pct.total_cmp(&a.margin_pct));
        }
        if self.fetched.is_some() && results.is_empty() && !self.job.busy() {
            ui.label("Sin resultados: faltan precios recientes de materiales o producto, o ninguno es rentable (prueba subir la antigüedad máxima o desmarcar «Solo rentables»).");
        }
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            if results.is_empty() {
                return;
            }
            egui::Grid::new("craft").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["Ítem", "Cant.", "Precio venta", "Materiales", "Coste neto", "Beneficio", "Margen"] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for r in results.iter().take(MAX_ROWS) {
                    let name = ui.label(db.name(&r.item_id));
                    if let Some(rec) = db.recipes.get(&r.item_id) {
                        let txt = rec
                            .resources
                            .iter()
                            .map(|x| format!("{} × {}{}", x.count, db.name(&x.id), if x.returnable { "" } else { " (no retorna)" }))
                            .collect::<Vec<_>>()
                            .join("\n");
                        name.on_hover_text(txt);
                    }
                    ui.label(r.amount.to_string());
                    ui.label(silver(r.product_price as f64));
                    ui.label(silver(r.material_cost));
                    ui.label(silver(r.net_cost));
                    ui.label(profit_text(ui, r.profit));
                    ui.label(format!("{:.1} %", r.margin_pct));
                    ui.end_row();
                }
            });
        });
    }

    fn calculate(&mut self, ctx: &egui::Context, db: &Db, server: Server) {
        let mut items: Vec<(String, Recipe)> = match self.mode {
            CalcMode::Refining => {
                let kind = REFINES[self.refine_kind].0;
                (2..=8)
                    .filter_map(|t| {
                        let id = if self.enchant == 0 {
                            format!("T{t}_{kind}")
                        } else {
                            format!("T{t}_{kind}_LEVEL{0}@{0}", self.enchant)
                        };
                        db.recipes.get(&id).map(|r| (id, r.clone()))
                    })
                    .collect()
            }
            CalcMode::Cooking | CalcMode::Equipment | CalcMode::Search => {
                let broad = self.filter.trim().is_empty() && self.tier == 0;
                if self.mode == CalcMode::Search && broad || self.mode == CalcMode::Equipment && broad && self.slot == 0 {
                    self.error = Some("Escribe un filtro o elige un tier.".into());
                    return;
                }
                let slot = SLOTS[self.slot].0;
                db.recipes
                    .iter()
                    .filter(|(id, _)| is_enchant(id, if self.mode == CalcMode::Cooking { 0 } else { self.enchant }))
                    .filter(|(id, _)| self.mode != CalcMode::Cooking || id.contains("_MEAL_"))
                    .filter(|(id, _)| {
                        self.mode != CalcMode::Equipment
                            || data::equipment_slot(id.split('@').next().unwrap_or(id)).is_some_and(|s| slot.is_empty() || s == slot)
                    })
                    .filter(|(id, _)| self.tier == 0 || data::tier_of(id) == Some(self.tier))
                    .filter(|(id, _)| db.matches(id, &self.filter))
                    .map(|(id, r)| (id.clone(), r.clone()))
                    .collect()
            }
        };
        items.sort_by(|a, b| a.0.cmp(&b.0));
        items.truncate(300);
        if items.is_empty() {
            self.error = Some("No hay recetas para esa selección.".into());
            return;
        }
        let mut ids: Vec<String> = items.iter().map(|(id, _)| id.clone()).collect();
        for (_, r) in &items {
            ids.extend(r.resources.iter().map(|x| x.id.clone()));
        }
        ids.sort();
        ids.dedup();
        let mut cities = vec![self.buy_city.clone(), self.sell_city.clone()];
        cities.dedup();
        self.error = None;
        self.items = items;
        self.fetched = Some(now());
        self.job.start(ctx, move || {
            let c: Vec<&str> = cities.iter().map(String::as_str).collect();
            api::fetch_prices(server, &ids, &c, 1)
        });
    }
}

// ───────────────────────── PvP ─────────────────────────

fn clean(s: &Option<String>) -> &str {
    s.as_deref().filter(|s| !s.is_empty()).unwrap_or("—")
}

/// Tabla de eventos. `me` resalta al jugador consultado (verde si mata, rojo si muere).
fn events_grid(ui: &mut egui::Ui, id: &str, events: &[&Event], me: &str) {
    egui::Grid::new(id).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
        for h in ["Fecha (UTC)", "Asesino", "Gremio", "IP", "Víctima", "Gremio", "IP", "Fama"] {
            ui.label(RichText::new(h).strong());
        }
        ui.end_row();
        for e in events {
            let ts = &e.time_stamp;
            ui.label(format!("{} {}", ts.get(5..10).unwrap_or(""), ts.get(11..16).unwrap_or(ts)));
            let mine = |n: &str| !me.is_empty() && n.eq_ignore_ascii_case(me);
            let k = RichText::new(&e.killer.name).color(good(ui));
            ui.label(if mine(&e.killer.name) { k.strong() } else { k });
            ui.label(clean(&e.killer.guild_name));
            ui.label(e.killer.average_item_power.map_or("—".into(), |v| format!("{v:.0}")));
            let v = RichText::new(&e.victim.name).color(bad(ui));
            ui.label(if mine(&e.victim.name) { v.strong() } else { v });
            ui.label(clean(&e.victim.guild_name));
            ui.label(e.victim.average_item_power.map_or("—".into(), |v| format!("{v:.0}")));
            ui.label(silver(e.total_victim_kill_fame as f64));
            ui.end_row();
        }
    });
}

struct PvpTab {
    query: String,
    search_job: Job<SearchResult>,
    result: Option<SearchResult>,
    events_job: Job<Vec<Event>>,
    events: Vec<Event>,
    event_filter: String,
    history_job: Job<Vec<Event>>,
    history: Option<(String, Vec<Event>)>,
    history_target: String,
    error: Option<String>,
}

impl PvpTab {
    fn new() -> Self {
        PvpTab {
            query: String::new(),
            search_job: Job::new(),
            result: None,
            events_job: Job::new(),
            events: Vec::new(),
            event_filter: String::new(),
            history_job: Job::new(),
            history: None,
            history_target: String::new(),
            error: None,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, server: Server) {
        if let Some(r) = self.search_job.take() {
            match r {
                Ok(v) => {
                    self.result = Some(v);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(r) = self.events_job.take() {
            match r {
                Ok(v) => {
                    self.events = v;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(r) = self.history_job.take() {
            match r {
                Ok(v) => {
                    self.history = Some((self.history_target.clone(), v));
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Jugador o gremio:");
            let resp = ui.add(egui::TextEdit::singleline(&mut self.query).desired_width(180.0));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let busy = self.search_job.busy();
            if (ui.add_enabled(!busy, egui::Button::new("Buscar")).clicked() || enter) && !busy && self.query.trim().len() >= 3 {
                let q = self.query.trim().to_string();
                self.event_filter = q.clone();
                self.search_job.start(ctx, move || api::search(server, &q));
            }
            if busy {
                ui.spinner();
            }
            ui.label(RichText::new("(mínimo 3 letras)").weak());
            ui.separator();
            let busy_e = self.events_job.busy();
            if ui.add_enabled(!busy_e, egui::Button::new("Muertes recientes")).clicked() {
                self.events_job.start(ctx, move || api::recent_events(server, 50));
            }
            if busy_e {
                ui.spinner();
            }
        });
        if let Some(e) = &self.error {
            ui.colored_label(bad(ui), e);
        }
        ui.separator();

        let mut open_history: Option<(String, String)> = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if let Some(res) = &self.result {
                ui.heading("Jugadores");
                if res.players.is_empty() {
                    ui.label(RichText::new("Sin resultados").weak());
                } else {
                    egui::Grid::new("players").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Nombre", "Gremio", "Fama de kills", "Fama de muertes", "Ratio", ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for p in &res.players {
                            ui.label(&p.name);
                            ui.label(clean(&p.guild_name));
                            ui.label(silver(p.kill_fame.unwrap_or(0) as f64));
                            ui.label(silver(p.death_fame.unwrap_or(0) as f64));
                            ui.label(p.fame_ratio.map_or("—".into(), |r| format!("{r:.2}")));
                            if ui.small_button("Historial").clicked() && !p.id.is_empty() {
                                open_history = Some((p.id.clone(), p.name.clone()));
                            }
                            ui.end_row();
                        }
                    });
                }
                ui.add_space(8.0);
                ui.heading("Gremios");
                if res.guilds.is_empty() {
                    ui.label(RichText::new("Sin resultados").weak());
                } else {
                    egui::Grid::new("guilds").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Nombre", "Alianza", "Fama de kills", "Fama de muertes"] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for g in &res.guilds {
                            ui.label(&g.name);
                            ui.label(clean(&g.alliance_name));
                            ui.label(silver(g.kill_fame.unwrap_or(0) as f64));
                            ui.label(silver(g.death_fame.unwrap_or(0) as f64));
                            ui.end_row();
                        }
                    });
                }
                ui.add_space(12.0);
            }

            if self.history_job.busy() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Cargando historial de {}…", self.history_target));
                });
            }
            if let Some((name, evs)) = &self.history {
                ui.heading(format!("Historial de {name}"));
                let kills = evs.iter().filter(|e| e.killer.name.eq_ignore_ascii_case(name)).count();
                let fame: u64 = evs.iter().filter(|e| e.killer.name.eq_ignore_ascii_case(name)).map(|e| e.total_victim_kill_fame).sum();
                ui.label(
                    RichText::new(format!("{} eventos recientes · {kills} kills · {} muertes · {} de fama ganada", evs.len(), evs.len() - kills, silver(fame as f64)))
                        .weak(),
                );
                if evs.is_empty() {
                    ui.label("Sin actividad reciente.");
                } else {
                    let refs: Vec<&Event> = evs.iter().collect();
                    events_grid(ui, "history", &refs, name);
                }
                ui.add_space(12.0);
            }

            if !self.events.is_empty() {
                ui.heading("Muertes recientes");
                ui.horizontal(|ui| {
                    ui.label("Resaltar/filtrar:");
                    ui.add(egui::TextEdit::singleline(&mut self.event_filter).hint_text("jugador o gremio").desired_width(180.0));
                });
                let f = self.event_filter.trim().to_lowercase();
                let hit = |s: &str| s.to_lowercase().contains(&f);
                let shown: Vec<&Event> = self
                    .events
                    .iter()
                    .filter(|e| {
                        f.is_empty()
                            || hit(&e.killer.name)
                            || hit(&e.victim.name)
                            || e.killer.guild_name.as_deref().is_some_and(hit)
                            || e.victim.guild_name.as_deref().is_some_and(hit)
                    })
                    .collect();
                if shown.is_empty() {
                    ui.label(RichText::new("Ninguna muerte reciente coincide (la lista solo trae las últimas 50 del servidor).").weak());
                } else {
                    events_grid(ui, "events", &shown, "");
                }
            }
        });
        if let Some((id, name)) = open_history {
            self.history_target = name;
            self.history = None;
            self.history_job.start(ctx, move || api::player_history(server, &id, 25));
        }
    }
}

// ───────────────────────── Ajustes guardados ─────────────────────────

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    server: Server,
    premium: bool,
    max_age_h: f64,
    buy_city: String,
    sell_city: String,
    rrr: f64,
    station_fee: f64,
    dark: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { server: Server::West, premium: true, max_age_h: 6.0, buy_city: "Caerleon".into(), sell_city: "Caerleon".into(), rrr: 15.2, station_fee: 0.0, dark: false }
    }
}

fn settings_path() -> std::path::PathBuf {
    data::cache_dir().join("settings.json")
}

fn load_settings() -> Settings {
    std::fs::read(settings_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

// ───────────────────────── App ─────────────────────────

pub struct App {
    tab: Tab,
    server: Server,
    premium: bool,
    dark: bool,
    max_age_h: f64,
    db: Option<Arc<Db>>,
    db_job: Job<Arc<Db>>,
    db_error: Option<String>,
    prices: PricesTab,
    calc: CalcTab,
    pvp: PvpTab,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let st = load_settings();
        let mut calc = CalcTab::new();
        calc.buy_city = st.buy_city;
        calc.sell_city = st.sell_city;
        calc.rrr = st.rrr;
        calc.station_fee = st.station_fee;
        let app = App {
            tab: Tab::Prices,
            server: st.server,
            premium: st.premium,
            dark: st.dark,
            max_age_h: st.max_age_h,
            db: None,
            db_job: Job::new(),
            db_error: None,
            prices: PricesTab::new(),
            calc,
            pvp: PvpTab::new(),
        };
        apply_theme(&cc.egui_ctx, app.dark);
        app.load_db(&cc.egui_ctx, false);
        app
    }

    fn load_db(&self, ctx: &egui::Context, force: bool) {
        self.db_job.start(ctx, move || data::load(force));
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let st = Settings {
            server: self.server,
            premium: self.premium,
            max_age_h: self.max_age_h,
            buy_city: self.calc.buy_city.clone(),
            sell_city: self.calc.sell_city.clone(),
            rrr: self.calc.rrr,
            station_fee: self.calc.station_fee,
            dark: self.dark,
        };
        if let Ok(json) = serde_json::to_vec_pretty(&st) {
            let _ = std::fs::write(settings_path(), json);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Al cerrar la ventana se sale del proceso sin esperar al cierre del contexto gráfico.
        if ctx.input(|i| i.viewport().close_requested()) {
            self.on_exit(None);
            std::process::exit(0);
        }
        if let Some(r) = self.db_job.take() {
            match r {
                Ok(db) => {
                    self.db = Some(db);
                    self.db_error = None;
                }
                Err(e) => self.db_error = Some(e),
            }
        }

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Albion Companion").heading().strong().color(ui.visuals().selection.bg_fill));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.dark { "Tema claro" } else { "Tema oscuro" };
                    if ui.button(label).clicked() {
                        self.dark = !self.dark;
                        apply_theme(ctx, self.dark);
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Servidor:");
                egui::ComboBox::from_id_salt("server").selected_text(self.server.label()).show_ui(ui, |ui| {
                    for s in Server::ALL {
                        ui.selectable_value(&mut self.server, s, s.label());
                    }
                });
                ui.separator();
                ui.checkbox(&mut self.premium, "Premium").on_hover_text("Impuesto de mercado 4 % con premium, 8 % sin él.");
                ui.label(RichText::new(format!("(impuesto {} %)", if self.premium { 4 } else { 8 })).weak());
                ui.separator();
                ui.label("Antigüedad máx. de datos:");
                ui.add(egui::DragValue::new(&mut self.max_age_h).range(0.5..=168.0).speed(0.25).suffix(" h"));
                ui.separator();
                let busy = self.db_job.busy();
                if ui.add_enabled(!busy, egui::Button::new("Actualizar datos de ítems")).clicked() {
                    self.load_db(ctx, true);
                }
                if busy {
                    ui.spinner();
                    ui.label("Cargando ítems y recetas…");
                } else if let Some(db) = &self.db {
                    ui.label(RichText::new(format!("{} ítems · {} recetas", db.names.len(), db.recipes.len())).weak());
                }
            });
            if let Some(e) = &self.db_error {
                ui.colored_label(bad(ui), e);
            }
            ui.horizontal(|ui| {
                for (t, label) in [(Tab::Prices, "Precios"), (Tab::Calc, "Calculadora"), (Tab::Pvp, "PvP")] {
                    ui.selectable_value(&mut self.tab, t, RichText::new(label).size(16.0).strong());
                }
            });
            ui.add_space(2.0);
        });

        let fees = Fees::new(self.premium);
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Prices => self.prices.ui(ui, ctx, &self.db, self.server, fees, self.max_age_h),
            Tab::Calc => self.calc.ui(ui, ctx, &self.db, self.server, fees, self.max_age_h),
            Tab::Pvp => self.pvp.ui(ui, ctx, self.server),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{silver, Settings};

    #[test]
    fn settings_roundtrip_and_tolerate_missing_fields() {
        let st = Settings { rrr: 24.8, ..Default::default() };
        let back: Settings = serde_json::from_slice(&serde_json::to_vec(&st).unwrap()).unwrap();
        assert_eq!(back.rrr, 24.8);
        let partial: Settings = serde_json::from_str(r#"{"premium":false}"#).unwrap();
        assert!(!partial.premium && partial.rrr == 15.2);
    }

    #[test]
    fn silver_is_grouped() {
        assert_eq!(silver(1234567.0), "1.234.567");
        assert_eq!(silver(-1500.0), "-1.500");
        assert_eq!(silver(12.0), "12");
    }
}
