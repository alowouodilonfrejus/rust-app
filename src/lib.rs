//! Bibliothèque du gestionnaire de tâches `rust-app`.
//!
//! Le binaire (`src/main.rs`) ne contient que l'interface en ligne de commande ;
//! la logique métier vit ici pour être testable indépendamment du terminal.

pub mod cli;
pub mod store;
pub mod style;
pub mod task;
pub mod web;
