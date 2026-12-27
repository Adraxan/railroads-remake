use crate::{XmlElement, XmlFile};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrainDefinition {
    pub id: String,
    pub year: Option<i32>,
    pub maximum_speed: Option<f64>,
    pub reference_speed: Option<f64>,
    pub power: Option<f64>,
    pub purchase_cost: Option<i64>,
    pub maintenance_cost: Option<i64>,
    pub model: Option<String>,
    pub source: String,
    pub data: XmlElement,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GoodDefinition {
    pub id: String,
    pub class: Option<String>,
    pub minimum_price: Option<i64>,
    pub maximum_price: Option<i64>,
    pub source: String,
    pub data: XmlElement,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IndustryDefinition {
    pub id: String,
    pub purchase_cost: Option<i64>,
    pub in_city: Option<i32>,
    pub source: String,
    pub data: XmlElement,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CityDefinition {
    pub id: String,
    pub city_type: Option<String>,
    pub start_x: Option<i32>,
    pub start_y: Option<i32>,
    pub source: String,
    pub data: XmlElement,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScenarioDefinition {
    pub source: String,
    pub name: Option<String>,
    pub currency: Option<String>,
    pub terrain_file: Option<String>,
    pub xml_files: BTreeMap<String, String>,
    pub data: XmlElement,
}

fn id(n: &XmlElement) -> Result<String> {
    n.value("szName").filter(|s| !s.is_empty()).map(String::from).context("Definition missing szName")
}
fn text(n: &XmlElement, field: &str) -> Option<String> {
    n.value(field).map(String::from)
}

impl TrainDefinition {
    pub fn from_xml(n: &XmlElement, source: &str) -> Result<Self> {
        Ok(Self {
            id: id(n)?,
            year: n.number("Year")?,
            maximum_speed: n.number("MaxSpeed")?,
            reference_speed: n.number("Speed0")?,
            power: n.number("Power")?,
            purchase_cost: n.number("Cost")?,
            maintenance_cost: n.number("MaintenanceCost")?,
            model: text(n, "szModel"),
            source: source.into(),
            data: n.clone(),
        })
    }
}
impl GoodDefinition {
    pub fn from_xml(n: &XmlElement, source: &str) -> Result<Self> {
        Ok(Self {
            id: id(n)?,
            class: text(n, "szClass"),
            minimum_price: n.number("MinPrice")?,
            maximum_price: n.number("MaxPrice")?,
            source: source.into(),
            data: n.clone(),
        })
    }
}
impl IndustryDefinition {
    pub fn from_xml(n: &XmlElement, source: &str) -> Result<Self> {
        Ok(Self { id: id(n)?, purchase_cost: n.number("iCost")?, in_city: n.number("bInCity")?, source: source.into(), data: n.clone() })
    }
}
impl CityDefinition {
    pub fn from_xml(n: &XmlElement, source: &str) -> Result<Self> {
        Ok(Self {
            id: id(n)?,
            city_type: text(n, "Type"),
            start_x: n.number("StartX")?,
            start_y: n.number("StartY")?,
            source: source.into(),
            data: n.clone(),
        })
    }
}
impl ScenarioDefinition {
    pub fn from_xml(file: &XmlFile) -> Result<Self> {
        anyhow::ensure!(file.tree.name == "RRTScenario", "Not a scenario XML");
        let n = &file.tree;
        Ok(Self {
            source: file.path.clone(),
            name: text(n, "szMapName"),
            currency: text(n, "Currency"),
            terrain_file: text(n, "szMapFileName"),
            xml_files: n.children.iter().filter(|n| n.name.ends_with("XMLFile")).map(|n| (n.name.clone(), n.text.trim().into())).collect(),
            data: n.clone(),
        })
    }
}
