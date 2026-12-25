//! Which joint of a skeleton is which part of a body.

use std::ops::Range;

use crate::Motions;

/// An arm or a leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limb {
    /// The upper arm or the thigh.
    pub upper: usize,
    /// The forearm or the shin.
    pub lower: usize,
    /// The hand or the foot.
    pub end: usize,
}

/// The parts of a body that is built like that of a person. What a skeleton does not have is
/// missing, so an animal has only some of them.
///
/// Names decide, as those programs write them that most models come from: Blender, Mixamo,
/// Unreal, Unity and VRM.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Build {
    /// The joint that carries the body.
    pub hips: Option<usize>,
    /// From the one above the hips up to the chest.
    pub spine: Vec<usize>,
    /// The neck, if it has one.
    pub neck: Option<usize>,
    /// The head.
    pub head: Option<usize>,
    /// The left and the right shoulder, which are above the arms.
    pub shoulders: [Option<usize>; 2],
    /// The left and the right arm.
    pub arms: [Option<Limb>; 2],
    /// The left and the right leg.
    pub legs: [Option<Limb>; 2],
    /// The left and the right joint of the toes.
    pub toes: [Option<usize>; 2],
    /// The joints of the fingers of the left and the right hand, from the hand outwards: thumb,
    /// index, middle, ring and little finger. Empty for those that are missing.
    pub fingers: [[Vec<usize>; 5]; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Hips,
    Spine,
    Neck,
    Head,
    Shoulder,
    UpperArm,
    LowerArm,
    Hand,
    UpperLeg,
    LowerLeg,
    Foot,
    Toes,
}

/// The words of a name in small letters: `DEF-upper_arm.R` and `mixamorig:RightArm` are cut
/// where letters end and where a large one begins.
pub(crate) fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut was_small = false;
    for c in name.chars() {
        let is_cut = !c.is_alphanumeric() || (c.is_uppercase() && was_small);
        if is_cut && words.last().is_some_and(|w| !w.is_empty()) {
            words.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(c.to_lowercase());
        }
        was_small = c.is_lowercase();
    }
    words.retain(|w| !w.is_empty());
    words
}

/// What a name says: the part, and 0 for left or 1 for right.
fn read(name: &str) -> (Option<Part>, Option<usize>) {
    let words = words(name);
    let has = |word: &str| {
        words
            .iter()
            .any(|w| w.trim_end_matches(char::is_numeric) == word)
    };
    let side = if has("l") || has("left") {
        Some(0)
    } else if has("r") || has("right") {
        Some(1)
    } else {
        None
    };
    // Helpers that only spread a twist, or that controls of an animator use.
    let is_helper = [
        "twist", "roll", "ik", "pole", "ctrl", "target", "end", "share", "tweak",
    ];
    // Fingers are named after the hand in many skeletons.
    let is_finger = [
        "thumb", "index", "middle", "ring", "pinky", "little", "finger", "palm",
    ];
    if is_helper.into_iter().chain(is_finger).any(has) {
        return (None, side);
    }
    let is = |all: &[&str]| all.iter().any(|w| has(w));
    let (upper, lower) = (is(&["upper", "up"]), is(&["lower", "low"]));
    let part = if is(&["toe", "toes", "toebase", "ball"]) {
        Part::Toes
    } else if is(&["foot", "ankle"]) {
        Part::Foot
    } else if is(&["shin", "calf", "knee", "lowerleg"]) || (lower && has("leg")) {
        Part::LowerLeg
    } else if is(&["thigh", "upperleg", "upleg"]) || (upper && has("leg")) {
        Part::UpperLeg
    } else if has("leg") {
        // Mixamo has `UpLeg` above `Leg`.
        Part::LowerLeg
    } else if is(&["hand", "wrist"]) {
        Part::Hand
    } else if is(&["forearm", "lowerarm", "elbow"]) || (has("arm") && (lower || has("fore"))) {
        Part::LowerArm
    } else if is(&["upperarm", "arm"]) {
        Part::UpperArm
    } else if is(&["shoulder", "clavicle", "collar"]) {
        Part::Shoulder
    } else if has("head") {
        Part::Head
    } else if has("neck") {
        Part::Neck
    } else if is(&["hips", "hip", "pelvis"]) {
        Part::Hips
    } else if is(&["spine", "chest", "abdomen", "torso", "upperchest"]) {
        Part::Spine
    } else {
        return (None, side);
    };
    (Some(part), side)
}

/// Which finger a name means, from the thumb on.
fn finger(name: &str) -> Option<usize> {
    let words = words(name);
    let has = |word: &str| {
        let plain = |w: &String| w.trim_end_matches(char::is_numeric) == word;
        words.iter().any(plain)
    };
    if ["metacarpal", "palm", "ik", "ctrl", "target", "end", "tip"]
        .into_iter()
        .any(has)
    {
        return None;
    }
    let names: [&[&str]; 5] = [
        &["thumb"],
        &["index"],
        &["middle"],
        &["ring"],
        &["pinky", "little"],
    ];
    let is = |all: &&[&str]| all.iter().any(|name| has(name));
    // Mixamo writes `LeftHandIndex1`, and others `indexFinger1`.
    names.iter().position(is)
}

impl Build {
    /// Finds the parts of a skeleton.
    pub fn of(motions: &Motions) -> Self {
        let joints = &motions.joints;
        let named: Vec<_> = joints.iter().map(|j| read(&j.name)).collect();
        let is_below = |joint: usize, above: usize| {
            let mut at = Some(joint);
            while let Some(here) = at {
                if here == above {
                    return true;
                }
                at = joints[here].parent;
            }
            false
        };
        // The highest one with a name and a side that hangs on another one.
        let find = |part: Part, side: Option<usize>, above: Option<usize>| {
            named.iter().enumerate().position(|(i, (p, s))| {
                let fits = *p == Some(part) && (side.is_none() || *s == side);
                fits && above.is_none_or(|a| i != a && is_below(i, a))
            })
        };
        let limb = |parts: [Part; 3], side: usize| {
            let upper = find(parts[0], Some(side), None)?;
            let lower = find(parts[1], Some(side), Some(upper))?;
            let end = find(parts[2], Some(side), Some(lower))?;
            Some(Limb { upper, lower, end })
        };
        let legs = [0, 1].map(|s| limb([Part::UpperLeg, Part::LowerLeg, Part::Foot], s));
        let arms = [0, 1].map(|s| limb([Part::UpperArm, Part::LowerArm, Part::Hand], s));
        let toes = [0, 1].map(|s| find(Part::Toes, Some(s), legs[s].map(|l| l.end)));
        // Without a name, it is what both legs hang on.
        let hips = find(Part::Hips, None, None).or_else(|| {
            let [Some(left), Some(right)] = legs else {
                return None;
            };
            let mut at = joints[left.upper].parent;
            while at.is_some_and(|a| !is_below(right.upper, a)) {
                at = joints[at?].parent;
            }
            at
        });
        let head = find(Part::Head, None, hips);
        let neck = find(Part::Neck, None, hips);
        // From the head or the neck down to the hips.
        let mut spine = Vec::new();
        let top = neck.or(head).or(arms[0].map(|a| a.upper));
        let mut at = top
            .and_then(|t| joints[t].parent)
            .filter(|_| hips.is_some());
        while let Some(here) = at.filter(|h| Some(*h) != hips) {
            if named[here].0 != Some(Part::Shoulder) {
                spine.push(here);
            }
            at = joints[here].parent;
        }
        if at.is_none() {
            // It was not above the hips at all.
            spine.clear();
        }
        spine.reverse();
        let fingers = arms.map(|arm| {
            let mut all: [Vec<usize>; 5] = Default::default();
            if let Some(arm) = arm {
                for joint in motions.under(arm.end).skip(1) {
                    if let Some(finger) = finger(&joints[joint].name) {
                        all[finger].push(joint);
                    }
                }
            }
            all
        });
        Self {
            hips,
            spine,
            neck,
            head,
            shoulders: [0, 1].map(|s| find(Part::Shoulder, Some(s), hips)),
            arms,
            legs,
            toes,
            fingers,
        }
    }

    /// The number of a joint by what it is, see [`Motions::joint`].
    pub(crate) fn joint(&self, name: &str) -> Option<usize> {
        let name = name.trim();
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        for (side, word) in ["left ", "right "].into_iter().enumerate() {
            let Some(part) = name
                .get(..word.len())
                .filter(|n| n.eq_ignore_ascii_case(word))
            else {
                continue;
            };
            let part = &name[part.len()..];
            let is = |other: &str| part.eq_ignore_ascii_case(other);
            let (arm, leg) = (self.arms[side], self.legs[side]);
            return if is("shoulder") {
                self.shoulders[side]
            } else if is("arm") {
                arm.map(|a| a.upper)
            } else if is("forearm") {
                arm.map(|a| a.lower)
            } else if is("hand") {
                arm.map(|a| a.end)
            } else if is("leg") {
                leg.map(|l| l.upper)
            } else if is("shin") {
                leg.map(|l| l.lower)
            } else if is("foot") {
                leg.map(|l| l.end)
            } else if is("toes") {
                self.toes[side]
            } else {
                None
            };
        }
        if is("hips") {
            self.hips
        } else if is("upper body") {
            self.spine.first().copied()
        } else if is("chest") {
            self.spine.last().copied()
        } else if is("neck") {
            self.neck
        } else if is("head") {
            self.head
        } else {
            None
        }
    }

    /// Whether it can stand on two legs.
    pub fn has_legs(&self) -> bool {
        self.hips.is_some() && self.legs.iter().all(Option::is_some)
    }

    /// Whether everything is there that a falling body needs.
    pub fn is_person(&self) -> bool {
        self.has_legs() && self.arms.iter().all(Option::is_some) && self.head.is_some()
    }
}

impl Motions {
    /// A joint and all that hang on it, by its number.
    pub fn under(&self, joint: usize) -> Range<usize> {
        let rest = self.joints.iter().skip(joint + 1);
        let count = rest.take_while(|j| j.parent >= Some(joint)).count();
        joint..joint + 1 + count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Joint, Spot};

    fn skeleton(names: &[(&str, Option<usize>)]) -> Motions {
        let joint = |(node, (name, parent)): (usize, &(&str, Option<usize>))| Joint {
            name: (*name).to_owned(),
            node,
            parent: *parent,
            rest: Spot::IDENTITY,
        };
        Motions {
            joints: names.iter().enumerate().map(joint).collect(),
            ..Motions::default()
        }
    }

    fn check(names: [&str; 22]) {
        let parents = [
            None,
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(3),
            Some(6),
            Some(7),
            Some(8),
            Some(9),
            Some(3),
            Some(11),
            Some(12),
            Some(13),
            Some(0),
            Some(15),
            Some(16),
            Some(0),
            Some(18),
            Some(19),
            Some(20),
        ];
        let named: Vec<_> = names.into_iter().zip(parents).collect();
        let build = Build::of(&skeleton(&named));
        let limb = |upper: usize| {
            let (lower, end) = (upper + 1, upper + 2);
            Some(Limb { upper, lower, end })
        };
        assert_eq!(build.hips, Some(0), "{names:?}");
        assert_eq!(build.spine, [1, 2, 3], "{names:?}");
        assert_eq!((build.neck, build.head), (Some(4), Some(5)), "{names:?}");
        assert_eq!(build.shoulders, [Some(6), Some(11)], "{names:?}");
        assert_eq!(build.arms, [limb(7), limb(12)], "{names:?}");
        assert_eq!(build.legs, [limb(15), limb(18)], "{names:?}");
        assert_eq!(build.toes, [None, Some(21)], "{names:?}");
        assert!(build.is_person());
        let mut fingers: [Vec<usize>; 5] = Default::default();
        fingers[1].push(10);
        assert_eq!(build.fingers[0], fingers, "{names:?}");
    }

    #[test]
    fn it_knows_the_names_of_the_usual_programs() {
        check([
            "mixamorig:Hips",
            "mixamorig:Spine",
            "mixamorig:Spine1",
            "mixamorig:Spine2",
            "mixamorig:Neck",
            "mixamorig:Head",
            "mixamorig:LeftShoulder",
            "mixamorig:LeftArm",
            "mixamorig:LeftForeArm",
            "mixamorig:LeftHand",
            "mixamorig:LeftHandIndex1",
            "mixamorig:RightShoulder",
            "mixamorig:RightArm",
            "mixamorig:RightForeArm",
            "mixamorig:RightHand",
            "mixamorig:LeftUpLeg",
            "mixamorig:LeftLeg",
            "mixamorig:LeftFoot",
            "mixamorig:RightUpLeg",
            "mixamorig:RightLeg",
            "mixamorig:RightFoot",
            "mixamorig:RightToeBase",
        ]);
        check([
            "pelvis",
            "spine_01",
            "spine_02",
            "spine_03",
            "neck_01",
            "head",
            "clavicle_l",
            "upperarm_l",
            "lowerarm_l",
            "hand_l",
            "index_01_l",
            "clavicle_r",
            "upperarm_r",
            "lowerarm_r",
            "hand_r",
            "thigh_l",
            "calf_l",
            "foot_l",
            "thigh_r",
            "calf_r",
            "foot_r",
            "ball_r",
        ]);
        check([
            "J_Bip_C_Hips",
            "J_Bip_C_Spine",
            "J_Bip_C_Chest",
            "J_Bip_C_UpperChest",
            "J_Bip_C_Neck",
            "J_Bip_C_Head",
            "J_Bip_L_Shoulder",
            "J_Bip_L_UpperArm",
            "J_Bip_L_LowerArm",
            "J_Bip_L_Hand",
            "J_Bip_L_Index1",
            "J_Bip_R_Shoulder",
            "J_Bip_R_UpperArm",
            "J_Bip_R_LowerArm",
            "J_Bip_R_Hand",
            "J_Bip_L_UpperLeg",
            "J_Bip_L_LowerLeg",
            "J_Bip_L_Foot",
            "J_Bip_R_UpperLeg",
            "J_Bip_R_LowerLeg",
            "J_Bip_R_Foot",
            "J_Bip_R_ToeBase",
        ]);
    }

    #[test]
    fn an_animal_has_what_it_has() {
        let build = Build::of(&skeleton(&[
            ("Root", None),
            ("Tail", Some(0)),
            ("Head", Some(0)),
        ]));
        assert_eq!(build.head, Some(2));
        assert!(!build.has_legs() && build.spine.is_empty());
    }
}
