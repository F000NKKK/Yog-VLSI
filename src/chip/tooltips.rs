//! Transitional wire projection of the native NBT codec. Yog Script owns all
//! presentation and registration; these imports disappear with the migrated codec.

use super::{Blueprint, ChipMeta};
use crate::content::Tier;
use yog_api::Schema;

#[derive(Schema)]
pub struct BlueprintTextData {
    pub name: String,
    pub tier: String,
    pub ports: u64,
    pub blocks: u64,
}

#[derive(Schema)]
pub struct ChipPortTextData {
    pub label: String,
    pub input: bool,
    pub output: bool,
}

#[derive(Schema)]
pub struct ChipTextData {
    pub name: String,
    pub tier: String,
    pub steps: u32,
    pub ports: Vec<ChipPortTextData>,
}

#[yog_api::yog_export]
pub fn tooltip_blueprint(snbt: String) -> Option<BlueprintTextData> {
    let bp = Blueprint::from_nbt(&snbt)?;
    Some(BlueprintTextData {
        name: bp.name,
        tier: bp.tier.name(),
        ports: bp.circuit.ports.len() as u64,
        blocks: bp.circuit.blocks.len() as u64,
    })
}

#[yog_api::yog_export]
pub fn tooltip_chip(snbt: String) -> Option<ChipTextData> {
    let meta = ChipMeta::from_nbt(&snbt)?;
    Some(ChipTextData {
        name: meta.name,
        tier: meta.tier.name(),
        steps: meta.tier.steps_per_tick(),
        ports: meta
            .ports
            .into_iter()
            .map(|p| ChipPortTextData {
                label: p.label,
                input: p.dir.inputs(),
                output: p.dir.outputs(),
            })
            .collect(),
    })
}

#[yog_api::yog_export]
pub fn tooltip_chip_items() -> Vec<String> {
    Tier::ALL
        .iter()
        .map(|tier| tier.chip().to_owned())
        .collect()
}

#[cfg(test)]
mod tests;
