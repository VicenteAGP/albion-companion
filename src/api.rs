//! Clientes HTTP: Albion Data Project (precios) y API oficial gameinfo (jugadores y eventos).

use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const BLACK_MARKET: &str = "Black Market";
pub const CITIES: [&str; 8] = [
    "Caerleon", "Bridgewatch", "Lymhurst", "Martlock", "Fort Sterling", "Thetford", "Brecilien", BLACK_MARKET,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Server {
    West,
    East,
    Europe,
}

impl Server {
    pub const ALL: [Server; 3] = [Server::West, Server::East, Server::Europe];

    pub fn label(self) -> &'static str {
        match self {
            Server::West => "América (West)",
            Server::East => "Asia (East)",
            Server::Europe => "Europa",
        }
    }
    fn data_host(self) -> &'static str {
        match self {
            Server::West => "west.albion-online-data.com",
            Server::East => "east.albion-online-data.com",
            Server::Europe => "europe.albion-online-data.com",
        }
    }
    fn game_host(self) -> &'static str {
        match self {
            Server::West => "gameinfo.albiononline.com",
            Server::East => "gameinfo-sgp.albiononline.com",
            Server::Europe => "gameinfo-ams.albiononline.com",
        }
    }
}

pub fn agent(secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(secs))
        .user_agent("albion-companion/0.1")
        .build()
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct PriceRow {
    pub item_id: String,
    pub city: String,
    #[serde(default)]
    pub sell_price_min: u64,
    #[serde(default)]
    pub sell_price_min_date: String,
    #[serde(default)]
    pub buy_price_max: u64,
    #[serde(default)]
    pub buy_price_max_date: String,
}

/// Precios actuales (calidad normal) de `ids` en `cities`.
pub fn fetch_prices(server: Server, ids: &[String], cities: &[&str], quality: u8) -> Result<Vec<PriceRow>, String> {
    let loc = cities.iter().map(|c| c.replace(' ', "%20")).collect::<Vec<_>>().join(",");
    let mut out = Vec::new();
    for chunk in ids.chunks(80) {
        let url = format!(
            "https://{}/api/v2/stats/prices/{}.json?locations={}&qualities={}",
            server.data_host(),
            chunk.join(","),
            loc,
            quality
        );
        let rows: Vec<PriceRow> = agent(30)
            .get(&url)
            .call()
            .map_err(|e| format!("Error de red: {e}"))?
            .into_json()
            .map_err(|e| format!("Respuesta inválida: {e}"))?;
        out.extend(rows);
    }
    Ok(out)
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Player {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub guild_name: Option<String>,
    #[serde(default)]
    pub kill_fame: Option<u64>,
    #[serde(default)]
    pub death_fame: Option<u64>,
    #[serde(default)]
    pub fame_ratio: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Guild {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub alliance_name: Option<String>,
    #[serde(default)]
    pub kill_fame: Option<u64>,
    #[serde(default)]
    pub death_fame: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct SearchResult {
    #[serde(default)]
    pub players: Vec<Player>,
    #[serde(default)]
    pub guilds: Vec<Guild>,
}

pub fn search(server: Server, text: &str) -> Result<SearchResult, String> {
    agent(20)
        .get(&format!("https://{}/api/gameinfo/search", server.game_host()))
        .query("q", text)
        .call()
        .map_err(|e| format!("Error de red: {e}"))?
        .into_json()
        .map_err(|e| format!("Respuesta inválida: {e}"))
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Actor {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub guild_name: Option<String>,
    #[serde(default)]
    pub average_item_power: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Event {
    #[serde(default)]
    pub time_stamp: String,
    #[serde(default)]
    pub total_victim_kill_fame: u64,
    #[serde(default)]
    pub killer: Actor,
    #[serde(default)]
    pub victim: Actor,
}

/// Últimas kills y muertes de un jugador, mezcladas y de la más reciente a la más antigua.
pub fn player_history(server: Server, player_id: &str, limit: u32) -> Result<Vec<Event>, String> {
    let mut all: Vec<Event> = Vec::new();
    for kind in ["kills", "deaths"] {
        let evs: Vec<Event> = agent(20)
            .get(&format!("https://{}/api/gameinfo/players/{}/{}", server.game_host(), player_id, kind))
            .query("limit", &limit.to_string())
            .call()
            .map_err(|e| format!("Error de red: {e}"))?
            .into_json()
            .map_err(|e| format!("Respuesta inválida: {e}"))?;
        all.extend(evs);
    }
    all.sort_by(|a, b| b.time_stamp.cmp(&a.time_stamp));
    Ok(all)
}

pub fn recent_events(server: Server, limit: u32) -> Result<Vec<Event>, String> {
    agent(20)
        .get(&format!("https://{}/api/gameinfo/events", server.game_host()))
        .query("limit", &limit.to_string())
        .query("offset", "0")
        .call()
        .map_err(|e| format!("Error de red: {e}"))?
        .into_json()
        .map_err(|e| format!("Respuesta inválida: {e}"))
}

#[cfg(test)]
mod network_tests {
    use super::*;

    /// Humo contra las APIs reales: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_apis_respond() {
        let rows = fetch_prices(Server::West, &["T4_BAG".to_string()], &["Caerleon", "Black Market"], 1).unwrap();
        assert!(!rows.is_empty());
        assert!(!search(Server::West, "Kirito").unwrap().players.is_empty());
        let evs = recent_events(Server::West, 5).unwrap();
        assert!(!evs.is_empty());
        let name = &evs[0].killer.name;
        let p = search(Server::West, name).unwrap().players.into_iter().find(|p| &p.name == name).unwrap();
        assert!(!player_history(Server::West, &p.id, 3).unwrap().is_empty());
    }
}
