use crate::{CityDefinition, DecodePolicy, GoodDefinition, IndustryDefinition, ScenarioDefinition, TrainDefinition, XmlFile, parse_xml};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub fn visit_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = vec![];
    fn visit(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir).with_context(|| format!("Cannot read {}", dir.display()))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                visit(&entry.path(), files)?;
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
        Ok(())
    }
    visit(root, &mut files)?;
    files.sort();
    Ok(files)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Catalog {
    pub documents: Vec<XmlFile>,
    pub trains: Vec<TrainDefinition>,
    pub goods: Vec<GoodDefinition>,
    pub industries: Vec<IndustryDefinition>,
    pub cities: Vec<CityDefinition>,
    pub scenarios: Vec<ScenarioDefinition>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileReference {
    pub source: String,
    pub field: String,
    pub requested: String,
    pub resolution: ReferenceResolution,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ResolutionTier {
    Adjacent,
    CommonXml,
    UniqueBasename,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ReferenceResolution {
    Empty,
    Found { path: String, tier: ResolutionTier },
    Missing,
    Ambiguous { candidates: Vec<String> },
}

impl Catalog {
    pub fn load(root: &Path, policy: DecodePolicy) -> Result<Self> {
        let mut catalog = Self { documents: vec![], trains: vec![], goods: vec![], industries: vec![], cities: vec![], scenarios: vec![] };
        for path in visit_files(root)?.into_iter().filter(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("xml"))) {
            let relative = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            let file = parse_xml(&relative, &fs::read(&path)?, policy)?;
            let root_name = file.tree.name.as_str();
            let mut records = vec![];
            match root_name {
                "RRTTrains" => {
                    for n in file.tree.named("Train") {
                        catalog.trains.push(TrainDefinition::from_xml(n, &relative)?);
                    }
                }
                "RRTGoods" => {
                    for n in file.tree.named("Good") {
                        catalog.goods.push(GoodDefinition::from_xml(n, &relative)?);
                    }
                }
                "RRTIndustries" => {
                    file.tree.descendants("RRTIndustry", &mut records);
                    for n in records {
                        catalog.industries.push(IndustryDefinition::from_xml(n, &relative)?);
                    }
                }
                "RRTCities" => {
                    file.tree.descendants("City", &mut records);
                    for n in records {
                        catalog.cities.push(CityDefinition::from_xml(n, &relative)?);
                    }
                }
                "RRTScenario" => catalog.scenarios.push(ScenarioDefinition::from_xml(&file)?),
                _ => {}
            }
            catalog.documents.push(file);
        }
        Ok(catalog)
    }

    pub fn references(&self) -> Vec<FileReference> {
        let mut paths: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for document in &self.documents {
            paths.entry(document.path.to_lowercase()).or_default().push(document.path.clone());
        }
        fn resolve(candidates: &[String], tier: ResolutionTier) -> ReferenceResolution {
            match candidates {
                [path] => ReferenceResolution::Found { path: path.clone(), tier },
                [] => ReferenceResolution::Missing,
                _ => ReferenceResolution::Ambiguous { candidates: candidates.to_vec() },
            }
        }
        self.scenarios
            .iter()
            .flat_map(|s| {
                s.xml_files.iter().map(|(field, requested)| {
                    let resolution = if requested.is_empty() {
                        ReferenceResolution::Empty
                    } else if requested.contains(['/', '\\', ':']) || requested == ".." {
                        ReferenceResolution::Missing
                    } else {
                        let adjacent = format!("{}/{}", s.source.rsplit_once('/').map_or("", |p| p.0), requested).to_lowercase();
                        let common = format!("Assets/XML/{requested}").to_lowercase();
                        if let Some(candidates) = paths.get(&adjacent) {
                            resolve(candidates, ResolutionTier::Adjacent)
                        } else if let Some(candidates) = paths.get(&common) {
                            resolve(candidates, ResolutionTier::CommonXml)
                        } else {
                            let candidates: Vec<String> = paths
                                .values()
                                .flatten()
                                .filter(|p| p.rsplit('/').next().is_some_and(|name| name.eq_ignore_ascii_case(requested)))
                                .cloned()
                                .collect();
                            resolve(&candidates, ResolutionTier::UniqueBasename)
                        }
                    };
                    FileReference { source: s.source.clone(), field: field.clone(), requested: requested.clone(), resolution }
                })
            })
            .collect()
    }
}
