//! Kinds of stations (RRT_Depots.xml): a city's come in sizes, and every kind of industry has its
//! annex. What a scenario's own list leaves out of a kind is as the common list has it.

use crate::network::{Serves, Station};
use crate::world::{World, read_xml};
use anyhow::Result;
use smr_data::XmlElement;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Depot {
    pub name: String,
    /// `iSize`: 1 the smallest of a city's; an annex has none.
    pub size: u32,
    pub annex: bool,
    /// Models of the building, and of its making (may be none); `fScale` of both.
    pub kfm: String,
    pub create: String,
    pub scale: f32,
    /// How far it reaches for track that is there (`InfluenceRadius`).
    pub influence_radius: f32,
    pub build_cost: i64,
    pub max_passengers: u32,
    /// `iLoadUnloadTurnTime`: SIM steps per stop action.
    pub turn_time: u32,
    /// `fPassengerAndMailModifier`.
    pub multiplier: f32,
    /// `StationNames`: what a city's stations are called, one for each railroad.
    pub names: Vec<String>,
    /// Goods an annex loads in another way (`AlternateLoadAnims`).
    pub others: Vec<String>,
}

/// The smallest of the game's own.
impl Default for Depot {
    fn default() -> Self {
        Self {
            size: 1,
            kfm: "DepotUS.kfm".into(),
            influence_radius: 300.0,
            build_cost: 50_000,
            max_passengers: 3,
            turn_time: 4,
            names: ["Depot", "Landing", "Crossing", "Junction"].map(|n| format!("@CITY {n}")).into(),
            ..Self::new("Depot")
        }
    }
}

impl Depot {
    /// How many tracks one station takes (version 1.1; three each in 1.0).
    pub fn tracks(&self) -> usize {
        if self.annex || self.size < 2 { 3 } else { 4 }
    }

    /// One of which a list has said nothing yet.
    fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            size: 0,
            annex: false,
            kfm: String::new(),
            create: String::new(),
            scale: 1.0,
            influence_radius: 0.0,
            build_cost: 0,
            max_passengers: 0,
            turn_time: 0,
            multiplier: 1.0,
            names: Vec::new(),
            others: Vec::new(),
        }
    }

    fn read(&mut self, d: &XmlElement) {
        fn number<T: std::str::FromStr>(d: &XmlElement, name: &str, to: &mut T) {
            if let Some(v) = d.value(name).and_then(|v| v.parse().ok()) {
                *to = v;
            }
        }
        number(d, "iSize", &mut self.size);
        number(d, "fScale", &mut self.scale);
        number(d, "InfluenceRadius", &mut self.influence_radius);
        number(d, "BuildCost", &mut self.build_cost);
        number(d, "iMaxPassengers", &mut self.max_passengers);
        number(d, "iLoadUnloadTurnTime", &mut self.turn_time);
        number(d, "fPassengerAndMailModifier", &mut self.multiplier);
        for (name, to) in [("szModel", &mut self.kfm), ("szCreateKFM", &mut self.create)] {
            if let Some(v) = d.value(name).filter(|v| !v.is_empty()) {
                *to = v.into();
            }
        }
        if let Some(v) = d.value("IsAnnex") {
            self.annex = v == "1" || v.eq_ignore_ascii_case("true");
        }
        if let Some(n) = d.child("StationNames").filter(|n| n.child("szStationName").is_some()) {
            self.names = n.named("szStationName").map(|n| n.text.trim().to_string()).collect();
        }
        if let Some(o) = d.child("AlternateLoadAnims") {
            self.others = o.named("Resource").filter_map(|r| Some(r.value("Name")?.to_string())).collect();
        }
    }
}

/// Every kind there is, in the order of the original's table.
#[derive(Clone, Default)]
pub struct Depots(Vec<Arc<Depot>>);

impl Depots {
    /// `theirs`: the scenario's own list.
    pub fn load(install: &Path, theirs: Option<&Path>) -> Result<Self> {
        let common = crate::lists::tree(install, "RRT_Depots.xml")?;
        let own = theirs.and_then(|p| read_xml(p).ok()).map(|x| x.tree);
        let mut all: Vec<Depot> = Vec::new();
        for list in std::iter::once(&common).chain(&own) {
            let mut defs = Vec::new();
            list.descendants("Depot", &mut defs);
            for d in defs {
                let Some(name) = d.value("szName").filter(|n| !n.is_empty()) else { continue };
                let k = all.iter().position(|x| x.name.eq_ignore_ascii_case(name)).unwrap_or(all.len());
                if k == all.len() {
                    all.push(Depot::new(name));
                }
                all[k].read(d);
            }
        }
        let order: Vec<String> =
            crate::tables::order(&all.iter().map(|d| d.name.as_str()).collect::<Vec<_>>()).into_iter().map(String::from).collect();
        all.sort_by_key(|d| order.iter().position(|n| *n == d.name));
        Ok(Self(all.into_iter().map(Arc::new).collect()))
    }

    pub fn all(&self) -> impl Iterator<Item = &Arc<Depot>> {
        self.0.iter()
    }

    pub fn called(&self, name: &str) -> Option<&Arc<Depot>> {
        self.0.iter().find(|d| d.name.eq_ignore_ascii_case(name))
    }

    /// The first of a city's kinds of that size.
    pub fn sized(&self, size: u32) -> Option<&Arc<Depot>> {
        self.0.iter().find(|d| !d.annex && d.size == size)
    }

    /// Give a station of a saved game back what its kind says.
    pub fn know(&self, s: &mut Station) {
        let kind = match s.serves {
            Serves::Industry(_) => self.annex(&s.name),
            Serves::City(_) => {
                self.called(&s.def.name).filter(|d| d.size == s.size).or_else(|| self.sized(s.size)).cloned().unwrap_or_default()
            }
        };
        s.def = kind;
    }

    /// (every kind of industry should have one)
    fn annex(&self, name: &str) -> Arc<Depot> {
        self.called(name)
            .cloned()
            .unwrap_or_else(|| Arc::new(Depot { annex: true, influence_radius: 500.0, build_cost: 25_000, ..Depot::new(name) }))
    }
}

impl World {
    /// The kind of station railroad `owner` puts up there: in a city the player the smallest, a rival the one called Depot.
    pub fn new_station(&self, serves: Serves, owner: usize) -> Arc<Depot> {
        match serves {
            Serves::City(_) => if owner == 0 { self.depots.sized(1) } else { self.depots.called("Depot") }.cloned().unwrap_or_default(),
            Serves::Industry(i) => self.depots.annex(&format!("{} Annex", self.industry_types[self.industries[i].ty].name)),
        }
    }
}

/// A saved game keeps a kind's name; [`Depots::know`] finds the rest.
pub mod by_name {
    use super::{Arc, Depot};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &Arc<Depot>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&d.name)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Depot>, D::Error> {
        Ok(Arc::new(Depot::new(&String::deserialize(d)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the original game"]
    fn the_games_kinds() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let all = Depots::load(&install, None).unwrap();
        let sizes: Vec<_> = (1..=4)
            .map(|n| all.sized(n).map(|d| (d.name.as_str(), d.build_cost, d.influence_radius, d.max_passengers, d.turn_time, d.multiplier)))
            .collect();
        assert_eq!(
            sizes,
            [
                Some(("Depot", 50_000, 300.0, 3, 4, 1.0)),
                Some(("Station", 100_000, 450.0, 6, 2, 1.25)),
                Some(("Terminal", 150_000, 600.0, 10, 1, 1.5)),
                None
            ]
        );
        assert_eq!(**all.sized(1).unwrap(), Depot { create: "DepotUS_Creation.kfm".into(), ..Default::default() });
        let farm = all.called("Sheep Farm Annex").unwrap();
        assert_eq!((farm.annex, farm.build_cost, farm.influence_radius, farm.turn_time, farm.multiplier), (true, 25_000, 500.0, 0, 1.0));
        assert_eq!(farm.others, ["Nitrates"]);
        // in France they look otherwise, the rest stays
        let french =
            Depots::load(&install, Some(&crate::files::file(&install, "Assets/XML/_SCENARIOS_/France/RRT_Depots_France.xml"))).unwrap();
        let d = french.sized(2).unwrap();
        assert_eq!((d.kfm.as_str(), d.build_cost, d.names.len()), ("StationEuro.kfm", 100_000, 4));
    }

    #[test]
    #[ignore = "needs the original game"]
    fn a_list_may_have_a_size_of_its_own() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let list = std::env::temp_dir().join(format!("smr-depots-{}.xml", std::process::id()));
        let kind = |size: u32, name: &str, cost: u32| {
            format!("<Depot><iSize>{size}</iSize><szName>{name}</szName><BuildCost>{cost}</BuildCost><fScale>1.3</fScale></Depot>")
        };
        std::fs::write(&list, format!("<RRTDepots>{}{}</RRTDepots>", kind(1, "Whistlestop", 25_000), kind(2, "Depot", 60_000))).unwrap();
        let mut world = World::load_us_east(&install).unwrap();
        world.depots = Depots::load(&install, Some(&list)).unwrap();
        let _ = std::fs::remove_file(&list);
        assert_eq!(["Whistlestop", "Terminal"].map(|n| world.depots.called(n).unwrap().scale), [1.3, 1.0]);
        let at = Serves::City(0);
        assert_eq!(
            [world.new_station(at, 0), world.new_station(at, 1)].map(|d| (d.name.clone(), d.size, d.build_cost)),
            [("Whistlestop".into(), 1, 25_000), ("Depot".into(), 2, 60_000)]
        );
        // a save knows the name, an older one the size alone
        let mut s = Station { size: 2, def: Arc::new(Depot::new("Depot")), ..Station::new("Dover", 0, at) };
        world.depots.know(&mut s);
        assert_eq!((s.def.name.as_str(), s.def.max_passengers), ("Depot", 3));
        (s.size, s.def) = (3, Default::default());
        world.depots.know(&mut s);
        assert_eq!(s.def.name, "Terminal");
    }
}
