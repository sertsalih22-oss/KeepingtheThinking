//! Fiziğin gördüğü dünya. Her engel, `GlobalTransform`'u merkez kabul edilen
//! `TILE` x `TILE` boyutunda bir dikdörtgendir; entity'yi kim spawn ederse etsin
//! (bir level yükleyici, bir editör ya da testler) fizik yalnız bu bileşenlere bakar.

use bevy::prelude::*;

/// Her yönden katı karo.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Component)]
pub struct Wall;

/// Tek yönlü platform: yalnız yukarıdan basılır, aşağı + zıplama ile içinden inilir.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Component)]
pub struct Platform;

/// Merdiven karosu: yukarı tuşuyla tutunulur. Sütunun en üst karosu,
/// tırmanmayan oyuncu için tek yönlü platform gibi davranır.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Component)]
pub struct Ladder;

/// Oyuncunun ebeveyni olabilecek dünya kökü. Oyuncu bir entity'nin çocuğuysa
/// hareket sistemleri, o ebeveyn `MovementWorld` taşıyana kadar bekler; ebeveyni
/// olmayan oyuncu hemen hareket eder.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Component)]
pub struct MovementWorld;
