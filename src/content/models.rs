//! The Java models E1 draws, box for box (client/models/*.java). Angles are Java's radians.

use super::model::{part, JPart};

const PI: f32 = std::f32::consts::PI;

/// ModelClockworkCrossbow (64x64, textures/models/clockworkCrossbow.png). `hookBolt`/`hookHead` and the three
/// `arrow*` anchors are never drawn in Java (zero-size boxes, hookBolt commented out).
pub(crate) const CROSSBOW: &[JPart] = &[
    part("wheel", (32, 17), [0.0, -2.5, -2.5], [1.0, 5.0, 5.0], [-4.0, 4.0, 9.0]),
    part("reloader1", (0, 41), [0.0, -0.5, -0.5], [7.0, 1.0, 1.0], [3.0, 3.0, 11.0]),
    part("reloader2", (0, 44), [0.0, -0.5, -0.5], [1.0, 4.0, 1.0], [6.0, 1.0, 0.0]).child_of("reloader1"),
    part("reloader3", (5, 45), [0.0, -1.0, -1.0], [5.0, 2.0, 2.0], [1.0, 3.0, 0.0]).child_of("reloader2"),
    part("sniperLeg1", (0, 50), [-0.5, 0.0, -0.5], [1.0, 7.0, 1.0], [-2.0, 3.0, -12.0]).rot(0.0, 0.0, 0.436_332_3),
    part("shape37", (0, 50), [0.0, 0.0, 0.0], [1.0, 2.0, 1.0], [0.3, 6.6, -0.5]).rot(0.0, 0.0, 1.134_464).child_of("sniperLeg1"),
    part("trigger", (0, 20), [0.0, 0.0, 0.0], [2.0, 4.0, 3.0], [-1.0, 4.0, 9.0]),
    part("sniperLeg1_1", (0, 50), [-0.5, 0.0, -0.5], [1.0, 7.0, 1.0], [2.0, 3.0, -12.0]).rot(0.0, 0.0, -0.436_332_3),
    part("shape38", (0, 50), [0.0, 0.0, 0.0], [1.0, 2.0, 1.0], [-0.7, 7.3, -0.5]).rot(0.0, 0.0, -1.134_464).child_of("sniperLeg1_1"),
    part("xbowBody", (0, 35), [-3.0, 0.0, -13.0], [6.0, 4.0, 25.0], [0.0, 0.0, 0.0]),
    part("point", (45, 16), [0.0, 0.0, 0.0], [4.0, 2.0, 3.0], [-2.0, 0.0, -16.0]),
    part("handle2", (39, 53), [0.0, 0.0, 0.0], [2.0, 4.0, 3.0], [-1.0, 0.0, 12.0]),
    part("magazine", (0, 16), [0.0, 0.0, 0.0], [10.0, 6.0, 12.0], [-5.0, 1.0, -7.0]),
    // leftArc1 > leftArc2 > leftArc3 > stringLeft
    part("leftArc1", (0, 36), [0.0, 0.0, 0.0], [8.0, 2.0, 2.0], [2.0, 0.1, -13.0]).rot(0.0, 0.523_598_8, 0.0),
    part("leftArc2", (0, 36), [0.0, 0.0, 0.0], [8.0, 2.0, 2.0], [8.0, 0.0, 0.0]).rot(0.0, -0.785_398_2, 0.0).child_of("leftArc1"),
    part("leftArc3", (0, 36), [0.0, 0.0, 0.0], [8.0, 2.0, 2.0], [8.0, 0.0, 0.0]).rot(0.0, -0.785_398_2, 0.0).child_of("leftArc2"),
    part("stringLeft", (56, 36), [-0.5, 0.0, -0.5], [1.0, 22.0, 1.0], [7.3, 0.3, 2.0]).rot(PI / 2.0, -0.523_598_8, 0.0).child_of("leftArc3"),
    // rightArc1 > rightArc2 > rightArc3 > stringRight
    part("rightArc1", (0, 36), [-8.0, 0.0, 0.0], [8.0, 2.0, 2.0], [-2.0, 0.1, -13.0]).rot(0.0, -0.523_598_8, 0.0),
    part("rightArc2", (0, 36), [0.0, 0.0, -2.0], [8.0, 2.0, 2.0], [-8.0, 0.0, 0.0]).rot(0.0, -2.367_539_2, 0.0).child_of("rightArc1"),
    part("rightArc3", (0, 36), [0.0, 0.0, -2.0], [8.0, 2.0, 2.0], [8.0, 0.0, 0.0]).rot(0.0, 0.785_398_2, 0.0).child_of("rightArc2"),
    part("stringRight", (56, 36), [-0.5, 0.0, -0.5], [1.0, 22.0, 1.0], [7.3, 0.3, -2.0]).rot(-PI / 2.0, 0.523_598_8, 0.0).child_of("rightArc3"),
];

/// `ModelClockworkCrossbow.handle`, drawn alone at scale 1/18 (`handle.render(1 / 18f)`).
pub(crate) const CROSSBOW_HANDLE: &[JPart] =
    &[part("handle", (39, 40), [0.0, -3.0, 1.0], [2.0, 10.0, 3.0], [-1.0, 5.0, 14.0]).rot(1.001_644_5, 0.0, 0.0)];

/// The render order of `ModelClockworkCrossbow.render` (root parts; arcs last).
pub(crate) const CROSSBOW_ORDER: &[&str] =
    &["wheel", "reloader1", "sniperLeg1", "trigger", "sniperLeg1_1", "xbowBody", "point", "handle2", "magazine", "leftArc1", "rightArc1"];

/// The three magazine arrow anchors (`arrow1..3`'s rotation points, children of `magazine`).
pub(crate) const CROSSBOW_ARROWS: [[f32; 3]; 3] = [[10.0, 1.0, 3.0], [10.0, 4.0, 3.0], [10.0, 7.0, 3.0]];

/// ModelAdventureHat (64x32, adventureHat_texture.png): three boxes on the head. Java's `render` gives each box the
/// head's angles (overwriting `wing`'s own tilt), so here they sit untilted under the head.
pub(crate) const HAT: &[JPart] = &[
    part("wing", (0, 0), [-6.0, -8.5, -6.0], [12.0, 1.0, 12.0], [0.0, 0.0, 0.0]).mirrored(),
    part("thing", (32, 21), [4.0, -9.0, -1.0], [1.0, 1.0, 2.0], [0.0, 0.0, 0.0]).mirrored(),
    part("top", (0, 21), [-4.0, -11.0, -4.0], [8.0, 3.0, 8.0], [0.0, 0.0, 0.0]).mirrored(),
];

/// ModelCampFire (32x32, textures/models/campFire.png).
pub(crate) const CAMPFIRE: &[JPart] = &[
    part("rock1", (0, 8), [-1.0, -2.0, 4.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock8", (0, 8), [-2.0, -2.0, -6.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("log", (6, 19), [0.0, -3.0, -2.0], [3.0, 3.0, 10.0], [0.0, 23.0, 0.0]).rot(0.364_250_2, 0.0, 0.0),
    part("rock4", (0, 8), [4.0, -1.0, -2.0], [2.0, 2.0, 2.0], [1.0, 23.0, 1.0]),
    part("stick4", (0, 17), [-0.5, -14.0, -0.5], [1.0, 14.0, 1.0], [-5.0, 24.0, -1.0]).rot(0.500_909_5, -1.912_357_3, 0.0),
    part("rock15", (0, 0), [6.0, -3.0, 1.0], [1.0, 1.0, 1.0], [0.0, 24.0, 0.0]),
    part("stick2", (0, 17), [-0.5, -14.0, -0.5], [1.0, 14.0, 1.0], [6.0, 22.0, 1.0]).rot(0.409_803_3, 1.548_107, 0.0),
    part("rock7", (10, 7), [-5.0, -2.0, -5.0], [3.0, 3.0, 3.0], [0.0, 23.0, 0.0]),
    part("rock16", (0, 0), [-5.0, -1.0, -2.0], [1.0, 1.0, 1.0], [0.0, 24.0, 0.0]),
    part("rock5", (0, 8), [-6.0, -2.0, -1.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock13", (0, 8), [3.0, -2.0, -5.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock6", (0, 0), [2.0, -1.0, -6.0], [1.0, 1.0, 1.0], [0.0, 24.0, 0.0]),
    part("stick1", (0, 17), [-0.5, -14.0, -0.5], [1.0, 14.0, 1.0], [-3.0, 24.0, 5.0]).rot(0.409_803_3, 0.728_500_4, 0.637_394_2),
    part("rock3", (0, 8), [-3.0, -2.0, 2.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock10", (0, 8), [0.0, -2.0, -7.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock11", (0, 8), [4.0, -2.0, 1.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock12", (10, 7), [1.0, -3.0, 3.0], [3.0, 3.0, 3.0], [0.0, 24.0, 0.0]),
    part("stick3", (0, 17), [-0.5, -14.0, -0.5], [1.0, 14.0, 1.0], [4.0, 24.0, -6.0]).rot(-0.546_288, -0.364_250_2, 0.0),
    part("rock17", (0, 0), [4.0, -1.0, 3.0], [1.0, 1.0, 1.0], [0.0, 24.0, 0.0]),
    part("rock9", (0, 8), [-4.0, -2.0, 0.0], [2.0, 2.0, 2.0], [-1.0, 24.0, 1.0]),
    part("rock14", (0, 8), [4.0, -2.0, -3.0], [2.0, 2.0, 2.0], [0.0, 24.0, 0.0]),
    part("rock2", (0, 0), [-2.0, -1.0, 4.0], [1.0, 1.0, 1.0], [0.0, 24.0, 0.0]),
];

/// ModelInflatableBoat (64x64, textures/models/inflatableBoat.png). `Axis` (with the blades) and `EngineBody`
/// (pistons, tank) show only on an inflated motorized boat.
pub(crate) const BOAT: &[JPart] = &[
    part("boatSides1", (0, 10), [-12.0, -9.0, -3.0], [24.0, 18.0, 4.0], [0.0, 4.0, 0.0]).rot(PI / 2.0, 0.0, 0.0),
    part("boatSides2", (0, 0), [-11.0, -7.0, -1.3], [22.0, 6.0, 3.0], [-11.0, 4.0, 0.0]).rot(0.0, 4.689_874, 0.0),
    part("boatSides3", (0, 0), [-11.0, -7.0, -1.0], [22.0, 6.0, 3.0], [11.0, 4.0, 0.0]).rot(0.0, PI / 2.0, 0.0),
    part("boatSides4", (0, 36), [-10.0, -7.0, -1.0], [20.0, 6.0, 3.0], [0.0, 4.0, -9.0]).rot(0.0, PI, 0.0),
    part("boatSides5", (0, 36), [-10.0, -7.0, -1.0], [20.0, 6.0, 3.0], [0.0, 4.0, 9.0]),
    part("Axis", (25, 55), [-0.5, -6.8, -0.5], [1.0, 8.0, 1.0], [16.0, 1.0, 0.0]).rot(PI, 0.045_553_09, -0.436_332_3),
    part("Blade1", (20, 48), [0.0, -0.5, -1.0], [4.0, 1.0, 2.0], [0.0, -7.0, 0.0]).rot(-0.349_065_8, 0.0, 0.0).child_of("Axis"),
    part("Blade2", (30, 48), [-1.0, -0.5, 0.0], [2.0, 1.0, 4.0], [0.0, -7.0, 0.0]).rot(0.0, 0.0, -0.349_065_8).child_of("Axis"),
    part("Blade3", (20, 48), [0.0, -0.5, -1.0], [4.0, 1.0, 2.0], [0.0, -7.0, 0.0]).rot(-0.349_065_8, 0.0, PI).child_of("Axis"),
    part("Blade4", (30, 48), [-1.0, -0.5, 0.0], [2.0, 1.0, 4.0], [0.0, -7.0, 0.0]).rot(-PI, 0.0, 0.349_065_8).child_of("Axis"),
    part("EngineBody", (0, 46), [-2.0, 0.0, 0.0], [4.0, 4.0, 4.0], [13.3, -3.0, 0.0]).rot(0.0, PI / 2.0, 0.0),
    part("EnginePistonLeft", (0, 55), [1.7, 1.0, -1.0], [4.0, 2.0, 2.0], [0.0, 0.0, 2.0]).rot(0.0, -0.785_398_2, 0.0).child_of("EngineBody"),
    part("EnginePistonRight", (13, 55), [1.7, 1.0, -1.0], [4.0, 2.0, 2.0], [0.0, 0.0, 2.0]).rot(0.0, -2.356_194_5, 0.0).child_of("EngineBody"),
    part("TankTop", (32, 58), [0.0, 0.0, 0.0], [5.0, 1.0, 5.0], [2.5, -6.0, -0.5]).rot(0.0, -PI / 2.0, 0.0).child_of("EngineBody"),
    part("TankBottom", (32, 58), [0.0, 5.0, 0.0], [5.0, 1.0, 5.0], [0.0, 0.0, 0.0]).child_of("TankTop"),
    part("TankWallRightFront", (16, 59), [0.0, 1.0, 0.0], [1.0, 4.0, 1.0], [0.0, 0.0, 0.0]).child_of("TankTop"),
    part("TankWallLeftFront", (16, 59), [4.0, 1.0, 0.0], [1.0, 4.0, 1.0], [0.0, 0.0, 0.0]).child_of("TankTop"),
    part("TankWallRightBack", (16, 59), [0.0, 1.0, 4.0], [1.0, 4.0, 1.0], [0.0, 0.0, 0.0]).child_of("TankTop"),
    part("TankWallLeftBack", (16, 59), [4.0, 1.0, 4.0], [1.0, 4.0, 1.0], [0.0, 0.0, 0.0]).child_of("TankTop"),
];
