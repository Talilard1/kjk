//! A droid built like a man, such as HK-47. Its body has a waist, a chest,
//! two arms with hands and two legs, and each of its joints has a man's
//! joint for its counterpart, but KOTOR gave them names of their own.
//!
//! It never moves as a man does. KOTOR made about 75 animations for HK-47
//! alone, and he walks, runs, stands, aims, shoots, kneels, kicks and throws
//! with those (`Build` finds them, `Moves` plays them). His joints take a
//! man's names (`name_joints`) for two reasons. The code that puts guns and
//! holsters on a body looks for those names. And the player who looks through
//! his eyes sees JA's arms hold his gun.

mod build;
mod leap;
mod moves;

use asset_odyssey::model::ModelIr;

pub use build::{Build, Local, shoots};
pub use moves::{Down, Gun, Helps, Moment, Moves, Posed, Stow, toward};

/// HK-47's joints, and a man's names for them.
const JOINTS: &[(&str, &str)] = &[
    ("Pelvis", "pelvis_g"),
    ("InnerTorso", "torso_g"),
    ("Fore_body", "torsoUpr_g"),
    ("Neck", "neck_g"),
    ("head", "head_g"),
    ("R_upper_arm", "rbicep_g"),
    ("R_lower_arm", "Rforearm_g"),
    ("L_hand01", "Rhand_g"),
    ("L_upper_arm", "lbicep_g"),
    ("L_lower_arm", "Lforearm_g"),
    ("L_hand", "Lhand_g"),
    ("R_thigh", "rthigh_g"),
    ("R_calf", "rshin_g"),
    ("R_foot", "rfoot_g"),
    ("R_Toe", "rfootT_g"),
    ("L_thigh", "lthigh_g"),
    ("L_calf", "lshin_g"),
    ("L_foot", "lfoot_g"),
    ("L_Toe", "lfootT_g"),
    // The fingers from the trigger finger to the little one, and the thumb.
    ("F-07", "RaFngrB_g"),
    ("F_07", "RaFngrT_g"),
    ("F-08", "RbFngrB_g"),
    ("F_08", "RbFngrT_g"),
    ("F-09", "RcFngrB_g"),
    ("F_09", "RcFngrT_g"),
    ("F-06", "RdFngrB_g"),
    ("F_06", "RdFngrT_g"),
    ("F-10", "RThumbB_g"),
    ("F_10", "RThumbT_g"),
    ("F-1", "LaFngrB_g"),
    ("F_1", "LaFngrT_g"),
    ("F-2", "LbFngrB_g"),
    ("F_2", "LbFngrT_g"),
    ("F-3", "LcFngrB_g"),
    ("F_3", "LcFngrT_g"),
    ("F-4", "LdFngrB_g"),
    ("F_4", "LdFngrT_g"),
    ("F-5", "LThumbB_g"),
    ("F_5", "LThumbT_g"),
];

/// How many of `JOINTS`, from the first, a droid must have to be built like
/// a man: all but its toes and its fingers.
const NEEDED: usize = 18;

/// A man's name for the droid joint `name`.
fn mans_name(name: &str) -> Option<&'static str> {
    JOINTS
        .iter()
        .find(|(own, _)| own.eq_ignore_ascii_case(name))
        .map(|&(_, man)| man)
}

/// Whether a skeleton with the joints `names` is a droid's built like a
/// man, under the names KOTOR gave them.
pub fn built_like_a_man<'a>(names: impl Iterator<Item = &'a str> + Clone) -> bool {
    JOINTS[..NEEDED]
        .iter()
        .filter(|(own, _)| !own.ends_with("Toe"))
        .all(|(own, _)| names.clone().any(|name| name.eq_ignore_ascii_case(own)))
}

/// Gives the joints of a droid built like a man a man's names, in its body
/// and in its own animations. Any other model stays as it is. Says whether
/// it was such a droid.
pub fn name_joints(ir: &mut ModelIr) -> bool {
    if !built_like_a_man(ir.nodes.iter().map(|node| node.name.as_str())) {
        return false;
    }
    for node in &mut ir.nodes {
        if let Some(man) = mans_name(&node.name) {
            node.name = man.to_string();
        }
    }
    for clip in &mut ir.animations {
        for track in &mut clip.tracks {
            if let Some(man) = mans_name(&track.node) {
                track.node = man.to_string();
            }
        }
    }
    true
}

/// Whether `ir` is a droid's body whose joints have a man's names
/// (`name_joints`). No man's body lacks its collar bones.
pub fn is_named(ir: &ModelIr) -> bool {
    let has = |wanted: &str| {
        ir.nodes
            .iter()
            .any(|node| node.name.eq_ignore_ascii_case(wanted))
    };
    JOINTS[..NEEDED]
        .iter()
        .filter(|(own, _)| !own.ends_with("Toe"))
        .all(|(_, man)| has(man))
        && !has("rcollar_g")
        && !has("lcollar_g")
}
