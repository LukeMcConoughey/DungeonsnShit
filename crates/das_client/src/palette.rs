//! Colours with meaning. Everything that signals something to the player gets
//! its colour here, so the colour-blind palettes reach all of it.

use bevy::prelude::*;
use das_rules::{
    effects::{DamageKind, Status},
    items::Rarity,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Vision {
    #[default]
    Standard,
    /// Deuteranopia and protanopia: hostile is orange, friendly is blue.
    RedGreen,
    /// Tritanopia: hostile is red, friendly is teal.
    BlueYellow,
}

impl Vision {
    pub const ALL: [Self; 3] = [Self::Standard, Self::RedGreen, Self::BlueYellow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::RedGreen => "Red-green",
            Self::BlueYellow => "Blue-yellow",
        }
    }

    /// Ground markings for attacks that will hurt you.
    pub fn hostile(self) -> LinearRgba {
        match self {
            Self::Standard => LinearRgba::rgb(1.0, 0.10, 0.05),
            Self::RedGreen => LinearRgba::rgb(1.0, 0.45, 0.0),
            Self::BlueYellow => LinearRgba::rgb(1.0, 0.05, 0.12),
        }
    }

    pub fn friendly(self) -> LinearRgba {
        match self {
            Self::Standard => LinearRgba::rgb(0.25, 0.75, 1.0),
            Self::RedGreen => LinearRgba::rgb(0.1, 0.45, 1.0),
            Self::BlueYellow => LinearRgba::rgb(0.0, 0.8, 0.7),
        }
    }

    pub fn health(self) -> Color {
        match self {
            Self::RedGreen => Color::srgb(0.85, 0.42, 0.05),
            _ => Color::srgb(0.72, 0.06, 0.07),
        }
    }
}

pub fn damage(kind: DamageKind) -> LinearRgba {
    match kind {
        DamageKind::Physical => LinearRgba::rgb(0.80, 0.70, 0.56),
        DamageKind::Fire => LinearRgba::rgb(0.95, 0.25, 0.035),
        DamageKind::Cold => LinearRgba::rgb(0.38, 0.62, 0.74),
        DamageKind::Storm => LinearRgba::rgb(0.56, 0.48, 0.86),
        DamageKind::Venom => LinearRgba::rgb(0.42, 0.56, 0.09),
    }
}

pub fn status(s: Status) -> LinearRgba {
    match s {
        Status::Burning => damage(DamageKind::Fire),
        Status::Chilled | Status::Frozen => damage(DamageKind::Cold),
        Status::Soaked => LinearRgba::rgb(0.15, 0.35, 0.75),
        Status::Oiled => LinearRgba::rgb(0.10, 0.07, 0.04),
        Status::Shocked => damage(DamageKind::Storm),
        Status::Bleeding => LinearRgba::rgb(0.7, 0.02, 0.02),
        Status::Poisoned => damage(DamageKind::Venom),
        Status::Stunned | Status::Staggered => LinearRgba::rgb(0.95, 0.48, 0.16),
    }
}

pub fn rarity(r: Rarity) -> Color {
    match r {
        Rarity::Common => Color::srgb(0.82, 0.80, 0.76),
        Rarity::Magic => Color::srgb(0.45, 0.62, 1.0),
        Rarity::Rare => Color::srgb(1.0, 0.86, 0.30),
        Rarity::Set => Color::srgb(0.32, 0.90, 0.48),
        Rarity::Legendary => Color::srgb(1.0, 0.50, 0.14),
    }
}

pub fn rarity_name(r: Rarity) -> &'static str {
    match r {
        Rarity::Common => "Common",
        Rarity::Magic => "Magic",
        Rarity::Rare => "Rare",
        Rarity::Set => "Set",
        Rarity::Legendary => "Legendary",
    }
}
