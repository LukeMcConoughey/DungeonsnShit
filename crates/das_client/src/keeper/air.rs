//! What it is like under each of the lands: the stone, the fire, and the
//! little light that comes from nowhere.

use bevy::prelude::*;

pub struct Air {
    /// Multiplies the paint of worked stone, with how bright wall tops are.
    pub stone: Vec4,
    /// The same for ground nobody has claimed.
    pub wild: Vec4,
    pub torch: Color,
    pub flame: LinearRgba,
    pub moon: Color,
    /// How strong that light is.
    pub power: f32,
}

pub fn of(land: usize) -> Air {
    let (stone, wild, torch, flame, moon, power) = match land {
        // Drowned: green lamps and wet slate.
        1 => (
            [0.58, 0.80, 0.78],
            [0.24, 0.45, 0.50],
            [0.50, 1.0, 0.68],
            [0.20, 1.6, 0.55],
            [0.58, 0.92, 0.95],
            2000.0,
        ),
        // Burnt: soot, and everything lit from below.
        2 => (
            [0.82, 0.58, 0.50],
            [0.48, 0.29, 0.25],
            [1.0, 0.46, 0.16],
            [3.2, 0.50, 0.05],
            [1.0, 0.70, 0.56],
            1700.0,
        ),
        // Buried: violet fire over bruised stone.
        3 => (
            [0.72, 0.68, 0.86],
            [0.38, 0.34, 0.54],
            [0.84, 0.58, 1.0],
            [1.0, 0.24, 1.6],
            [0.78, 0.78, 1.0],
            1900.0,
        ),
        // Royal: pale marble and a great many candles.
        4 => (
            [1.06, 0.98, 0.80],
            [0.54, 0.50, 0.42],
            [1.0, 0.82, 0.52],
            [2.8, 1.10, 0.28],
            [1.0, 0.95, 0.82],
            2500.0,
        ),
        // The last night: cold fire.
        5 => (
            [0.58, 0.66, 0.84],
            [0.20, 0.26, 0.44],
            [0.42, 0.68, 1.0],
            [0.16, 0.55, 1.7],
            [0.55, 0.68, 1.0],
            1500.0,
        ),
        _ => (
            [0.84, 0.78, 0.74],
            [0.40, 0.46, 0.56],
            [1.0, 0.66, 0.34],
            [2.7, 0.66, 0.08],
            [0.90, 0.91, 0.94],
            2100.0,
        ),
    };
    let [r, g, b] = flame;
    Air {
        stone: Vec3::from(stone).extend(0.55),
        wild: Vec3::from(wild).extend(0.62),
        torch: Color::srgb_from_array(torch),
        flame: LinearRgba::new(r, g, b, 0.7),
        moon: Color::srgb_from_array(moon),
        power,
    }
}
