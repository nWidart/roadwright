//! Building models, road types and tuning values for the browser.

use super::{FLOATS_PER_VEHICLE, kind_number};
use sim::catalogue::{ROADS, RoadGroup};
use sim::graph::LANE_WIDTH;
use sim::town;
use sim::town::{Model, PARK_REACH, PAVEMENT, PenaltyKind, Placement};
use sim::world::{DT, VEHICLE_LENGTH};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn step_seconds() -> f32 {
    DT
}

#[wasm_bindgen]
pub fn steps_per_day() -> u32 {
    (town::DAY / DT).round() as u32
}

#[wasm_bindgen]
pub fn lane_width() -> f32 {
    LANE_WIDTH
}

#[wasm_bindgen]
pub fn vehicle_length() -> f32 {
    VEHICLE_LENGTH
}

#[wasm_bindgen]
pub fn floats_per_vehicle() -> usize {
    FLOATS_PER_VEHICLE
}

/// Width of the pavement between a road and the buildings on it, m.
#[wasm_bindgen]
pub fn pavement() -> f32 {
    PAVEMENT
}

/// How near a park has to be to a home to keep it happy, m.
#[wasm_bindgen]
pub fn park_reach() -> f32 {
    PARK_REACH
}

/// How far what a model of building, by its number, does to the homes
/// round it reaches, m: the good of a park or the noise of work. 0 for one
/// that does nothing to them.
#[wasm_bindgen]
pub fn model_reach(model: usize) -> f32 {
    model_number(model).map_or(0.0, town::reach)
}

/// How many times as long as on empty roads drives to and from work can
/// take before nobody moves to town.
#[wasm_bindgen]
pub fn growth_stops_at() -> f32 {
    town::SLOW_COMMUTE
}

/// How many times as long as on empty roads drives to and from work can
/// take before the town grows slower.
#[wasm_bindgen]
pub fn growth_slows_at() -> f32 {
    town::BEARABLE_COMMUTE
}

/// How many models of building there are. They are numbered from 0: homes,
/// then work, then leisure.
#[wasm_bindgen]
pub fn model_count() -> usize {
    Model::ALL.len()
}

/// Tunes the game by `json`, the tuning file of the admin panel's `page`
/// (`buildings`, `levels` or `freight`): see `sim::tuning`. A new game uses it. Says
/// what is wrong with the file, or nothing if it fits.
#[wasm_bindgen]
pub fn set_tuning(page: &str, json: &str) -> String {
    sim::tuning::set(page, json).err().unwrap_or_default()
}

/// How long a producer with `workers` takes to make a load of goods, s.
#[wasm_bindgen]
pub fn freight_load_time(workers: u32) -> f32 {
    sim::tuning::with(|tuning| tuning.freight.load_time(workers))
}

/// The name of a model in `tuning/buildings.json`, such as
/// `small_residential`. Empty if there is no such model.
#[wasm_bindgen]
pub fn model_key(model: usize) -> String {
    model_number(model).map_or(String::new(), Model::key)
}

/// The name of a model. Empty if there is no such model.
#[wasm_bindgen]
pub fn model_name(model: usize) -> String {
    model_number(model).map_or(String::new(), |model| model.spec().name.to_string())
}

/// The name of the freight good with this number, the bit that
/// `supply_sites` sets for it. Empty if there is no such good.
#[wasm_bindgen]
pub fn resource_name(resource: u32) -> String {
    town::Resource::ALL
        .get(resource as usize)
        .map_or(String::new(), |r| r.name().to_string())
}

/// What a model is for: 0 residential, 1 commercial, 2 office, 3 production.
#[wasm_bindgen]
pub fn model_kind(model: usize) -> u32 {
    model_number(model).map_or(0, |model| kind_number(model.spec().kind) as u32)
}

/// Terrain rule for a model: 0 dry land, 1 fertile green soil, 2 near mountain,
/// 3 near water.
#[wasm_bindgen]
pub fn model_placement(model: usize) -> u32 {
    model_number(model).map_or(0, |model| match model.spec().placement {
        Placement::DryLand => 0,
        Placement::Fertile => 1,
        Placement::NearMountain => 2,
        Placement::NearWater => 3,
    })
}

/// Human-readable label for a satisfaction penalty code.
#[wasm_bindgen]
pub fn penalty_label(code: u32) -> String {
    match code {
        0 => PenaltyKind::NearbyCommercial.label(),
        1 => PenaltyKind::WorkplaceAccess.label(),
        2 => PenaltyKind::MapWideAccess.label(),
        3 => PenaltyKind::WorkerAccess.label(),
        4 => PenaltyKind::SupplyDelivery.label(),
        5 => PenaltyKind::AirPollution.label(),
        6 => PenaltyKind::NoisePollution.label(),
        _ => "",
    }
    .to_string()
}

/// What a model does for the town: a few words each, with " · " between.
#[wasm_bindgen]
pub fn model_facts(model: usize) -> String {
    model_number(model).map_or(String::new(), |model| model.spec().lines().join(" · "))
}

/// The width of a model along its road and its depth back from it, m.
#[wasm_bindgen]
pub fn model_size(model: usize) -> Vec<f32> {
    model_number(model).map_or(Vec::new(), |model| model.size().to_array().to_vec())
}

/// The width and the depth of each smaller plot that the game gives a model
/// on tight land, m. Empty for a model that always has its full size.
#[wasm_bindgen]
pub fn model_smaller_sizes(model: usize) -> Vec<f32> {
    let sizes = model_number(model)
        .into_iter()
        .flat_map(Model::smaller_sizes);
    sizes.flat_map(|size| size.to_array()).collect()
}

pub(super) fn model_number(model: usize) -> Option<Model> {
    Model::ALL.get(model).copied()
}

/// How many kinds of road the road tool lays. They are numbered from 0,
/// group by group, narrowest first.
#[wasm_bindgen]
pub fn road_type_count() -> usize {
    ROADS.len()
}

/// The name of a kind of road. Empty if there is no such kind.
#[wasm_bindgen]
pub fn road_type_name(road: usize) -> String {
    ROADS
        .get(road)
        .map_or(String::new(), |road| road.name.to_string())
}

/// The group a kind of road is in, by its number in `road_group_name`.
#[wasm_bindgen]
pub fn road_type_group(road: usize) -> usize {
    ROADS.get(road).map_or(0, |road| {
        RoadGroup::ALL
            .iter()
            .position(|&group| group == road.group)
            .unwrap_or(0)
    })
}

/// The lanes of a kind of road each way: forward, then backward, which is 0
/// on a one-way road.
#[wasm_bindgen]
pub fn road_type_lanes(road: usize) -> Vec<u8> {
    ROADS.get(road).map_or(Vec::new(), |road| {
        vec![road.lanes.forward, road.lanes.backward]
    })
}

/// The speed limit of a kind of road, km/h.
#[wasm_bindgen]
pub fn road_type_speed(road: usize) -> u32 {
    ROADS.get(road).map_or(0, |road| road.speed)
}

/// How many groups of road there are.
#[wasm_bindgen]
pub fn road_group_count() -> usize {
    RoadGroup::ALL.len()
}

/// The name of a group of road. Empty if there is no such group.
#[wasm_bindgen]
pub fn road_group_name(group: usize) -> String {
    RoadGroup::ALL
        .get(group)
        .map_or(String::new(), |group| group.name().to_string())
}
