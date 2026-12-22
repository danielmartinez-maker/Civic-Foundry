//! A whole city: its world, and the systems that run on it, ported from
//! `src/simulation/`. TypeScript remains authoritative, and results must match
//! it bit for bit.

mod abi;
pub mod building_types;
pub mod buildings;
pub mod city;
pub mod congestion;
pub mod coverage;
pub mod junctions;
pub mod lots;
pub mod massing;
pub mod neighborhoods;
pub mod network;
pub mod occupancy;
pub mod patients;
pub mod power;
pub mod road_groups;
pub mod roads;
pub mod routes;
pub mod service_demand;
pub mod services;
pub mod sewage;
pub mod signals;
pub mod traffic;
pub mod treasury;
pub mod upkeep;
pub mod uses;
pub mod utilities;
pub mod waste_sites;
pub mod water;
pub mod weather;
pub mod zones;
pub mod zoning_rules;
