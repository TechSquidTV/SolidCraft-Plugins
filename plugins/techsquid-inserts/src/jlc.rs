//! The eight inserts JLC3DP, JLCPCB's 3D printing service, installs in a printed part.
//! Sizes are millimetres.
//!
//! Source: JLC3DP, "Threaded Insert Service", last updated 2026-11-20,
//! <https://jlc3dp.com/help/article/threaded-insert-service>: the dimension table, and the
//! hole and insert drawing of each type. `rows_match_jlc3dp` repeats the table.
//! `docs/sources/jlc3dp.md` records how the drawings settle what the table leaves open.
//!
//! JLC3DP takes no other insert and no other hole, so nothing here is adjustable.

use crate::knurl;

/// The plastic JLC3DP asks for around every hole.
pub const WALL: f64 = 3.0;
/// The flat area JLC3DP asks for where an insert goes in, on each side.
pub const FLAT: f64 = 14.0;

/// The step a flange sits in, cut from the face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counterbore {
    pub diameter: f64,
    pub depth: f64,
}

/// What the outside of an insert looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// Two straight knurls with a smooth groove between them.
    Knurled,
    /// A tapered flange over five barbs.
    Barbed,
    /// A knurl, a ring and three barbs, slotted from the tip.
    SlottedBarbs,
    /// A flat flange over a knurl, slotted from the tip.
    SlottedFlange,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insert {
    /// Permanent catalog key; independent of the label shown in the dialog.
    pub id: &'static str,
    /// JLC3DP's name for the type, which an order has to quote.
    pub part: &'static str,
    /// What the dialog shows: thread, length and JLC3DP's name.
    pub label: &'static str,
    pub thread: &'static str,
    /// Basic major diameter of the thread.
    pub major: f64,
    pub length: f64,
    /// Outside diameter of the knurl or barbs.
    pub diameter: f64,
    pub hole: f64,
    /// Depth of the narrow hole. With a counterbore it starts at the counterbore's floor.
    pub hole_depth: f64,
    pub counterbore: Option<Counterbore>,
    pub form: Form,
}

pub const DEFAULT_PART: &str = "M3*4*5";

/// The dialog's order: by thread, then length.
pub const ALL: [Insert; 8] = [
    Insert {
        id: "m3-4-3",
        part: "M3*4*3",
        label: "M3 × 3 (M3*4*3)",
        thread: "M3",
        major: 3.0,
        length: 3.0,
        diameter: 4.0,
        hole: 3.6,
        hole_depth: 5.0,
        counterbore: None,
        form: Form::Knurled,
    },
    Insert {
        id: "m3-4-5",
        part: "M3*4*5",
        label: "M3 × 5 (M3*4*5)",
        thread: "M3",
        major: 3.0,
        length: 5.0,
        diameter: 4.0,
        hole: 3.6,
        hole_depth: 7.0,
        counterbore: None,
        form: Form::Knurled,
    },
    Insert {
        id: "dplk-m3",
        part: "DPLK-M3",
        label: "M3 × 5.8 slotted (DPLK-M3)",
        thread: "M3",
        major: 3.0,
        length: 5.8,
        diameter: 4.5,
        hole: 3.9,
        hole_depth: 7.0,
        counterbore: None,
        form: Form::SlottedBarbs,
    },
    Insert {
        id: "tth-m3-6.25",
        part: "TTH-M3*6.25-HD4.7",
        label: "M3 × 6.25 flanged (TTH-M3*6.25-HD4.7)",
        thread: "M3",
        major: 3.0,
        length: 6.25,
        diameter: 4.73,
        hole: 4.0,
        hole_depth: 7.0,
        counterbore: Some(Counterbore {
            diameter: 4.7,
            depth: 1.0,
        }),
        form: Form::Barbed,
    },
    Insert {
        id: "elh1-m3-5.8",
        part: "ELH1-M3*5.8*0.56-HD5.56",
        label: "M3 × 6.36 flanged, slotted (ELH1-M3*5.8*0.56-HD5.56)",
        thread: "M3",
        major: 3.0,
        // The drawing: 5.8 under a 0.56 flange. The table rounds the sum to 6.4.
        length: 6.36,
        diameter: 4.22,
        hole: 3.8,
        hole_depth: 7.0,
        counterbore: Some(Counterbore {
            diameter: 5.6,
            depth: 0.8,
        }),
        form: Form::SlottedFlange,
    },
    Insert {
        id: "m4-5-4",
        part: "M4*5*4",
        label: "M4 × 4 (M4*5*4)",
        thread: "M4",
        major: 4.0,
        length: 4.0,
        diameter: 5.0,
        hole: 4.6,
        hole_depth: 6.0,
        counterbore: None,
        form: Form::Knurled,
    },
    Insert {
        id: "m4-5-8",
        part: "M4*5*8",
        label: "M4 × 8 (M4*5*8)",
        thread: "M4",
        major: 4.0,
        length: 8.0,
        diameter: 5.0,
        hole: 4.6,
        hole_depth: 10.0,
        counterbore: None,
        form: Form::Knurled,
    },
    Insert {
        id: "m5-6-5",
        part: "M5*6*5",
        label: "M5 × 5 (M5*6*5)",
        thread: "M5",
        major: 5.0,
        length: 5.0,
        diameter: 6.3,
        hole: 5.9,
        hole_depth: 7.0,
        counterbore: None,
        form: Form::Knurled,
    },
];

/// The type with this JLC3DP name, however it is cased.
pub fn find(part: &str) -> Option<&'static Insert> {
    ALL.iter()
        .find(|insert| insert.part.eq_ignore_ascii_case(part.trim()))
}

/// A band of straight or twisted teeth around the core.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knurl {
    /// Where it starts, measured from the face toward the tip.
    pub from_face: f64,
    pub length: f64,
    pub root: f64,
    pub twist_deg: f64,
}

/// A slot right across the insert, from this depth out through the tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub from_face: f64,
    pub width: f64,
}

/// The solids that make one insert, before its bore.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Half of the revolved section: x is the radius and y the depth from the face.
    pub core: Vec<[f64; 2]>,
    pub knurls: Vec<Knurl>,
    pub slot: Option<Slot>,
}

/// Points around a JLC3DP knurl, finer than CNC Kitchen's.
pub const TEETH: usize = 24;
/// The knurl's valley stays this far outside the core, so the two never meet in a line.
const VALLEY: f64 = 0.05;
/// One barb: a steep side facing the open end, then a taper toward the tip.
const BARB: f64 = 0.9;
const BARB_CREST: f64 = 0.3;
/// The flat flange of ELH1, from its drawing.
const FLAT_FLANGE: f64 = 0.56;

impl Insert {
    /// Depth of the whole hole from the face, its counterbore included.
    pub fn total_depth(&self) -> f64 {
        self.hole_depth + self.counterbore.map_or(0.0, |step| step.depth)
    }

    /// How far the open face sits below the part's face. ELH1's counterbore is deeper than
    /// its flange, and the flange is taken to rest on the step: JLC3DP shows no installed
    /// insert. TTH's flange tapers over the whole of its counterbore.
    pub fn seat_depth(&self) -> f64 {
        match (self.form, self.counterbore) {
            (Form::SlottedFlange, Some(step)) => step.depth - FLAT_FLANGE,
            _ => 0.0,
        }
    }

    /// The outside, to the drawn overall sizes. JLC3DP dimensions the length, the outside
    /// diameter and the flange. The proportions between them are read off its drawings,
    /// and teeth and barbs are simplified: they show the type and are no thread form.
    pub fn shape(&self) -> Shape {
        let (crest, length) = (self.diameter / 2.0, self.length);
        // The core under the teeth fills the plastic hole.
        let core = self.hole / 2.0;
        let barbs = |points: &mut Vec<[f64; 2]>, from: f64, count: usize| {
            for i in 0..count {
                let start = from + BARB * i as f64;
                points.push([crest, start + BARB_CREST]);
                points.push([core, start + BARB]);
            }
        };
        match self.form {
            Form::Knurled => {
                let core = crest * 0.9;
                let band = length * 0.375;
                let knurl = |from_face| Knurl {
                    from_face,
                    length: band,
                    root: crest * 0.93,
                    twist_deg: 0.0,
                };
                Shape {
                    core: vec![[0.0, 0.0], [core, 0.0], [core, length], [0.0, length]],
                    knurls: vec![knurl(0.0), knurl(length - band)],
                    slot: None,
                }
            }
            Form::Barbed => {
                let flange = self.flange();
                let mut points = vec![
                    [0.0, 0.0],
                    [flange, 0.0],
                    [flange, 0.4],
                    [core, 1.0],
                    [core, 1.2],
                ];
                barbs(&mut points, 1.2, 5);
                points.extend([[core - 0.25, length], [0.0, length]]);
                Shape {
                    core: points,
                    knurls: vec![],
                    slot: None,
                }
            }
            Form::SlottedBarbs => {
                let mut points = vec![
                    [0.0, 0.0],
                    [core, 0.0],
                    [core, 1.34],
                    [crest, 1.34],
                    [crest, 1.7],
                    [core, 1.7],
                    [core, 2.07],
                    [crest, 2.07],
                    [crest, 2.7],
                    [core, 2.7],
                ];
                barbs(&mut points, 2.7, 3);
                points.extend([[core - 0.25, length], [0.0, length]]);
                Shape {
                    core: points,
                    knurls: vec![Knurl {
                        from_face: 0.0,
                        length: 1.03,
                        root: core + VALLEY,
                        twist_deg: -20.0,
                    }],
                    slot: Some(Slot {
                        from_face: 0.7,
                        width: 0.65,
                    }),
                }
            }
            Form::SlottedFlange => {
                let (flange, thickness) = (self.flange(), FLAT_FLANGE);
                let neck = thickness + 0.4;
                Shape {
                    core: vec![
                        [0.0, 0.0],
                        [flange, 0.0],
                        [flange, thickness],
                        [core, thickness],
                        [core, length],
                        [0.0, length],
                    ],
                    knurls: vec![Knurl {
                        from_face: neck,
                        length: length - neck,
                        root: core + VALLEY,
                        twist_deg: 0.0,
                    }],
                    slot: Some(Slot {
                        from_face: 1.5,
                        width: 0.5,
                    }),
                }
            }
        }
    }

    /// The flange's radius: it fills its counterbore.
    fn flange(&self) -> f64 {
        self.counterbore.map_or(0.0, |step| step.diameter / 2.0)
    }

    /// The knurl's section, points and valleys.
    pub fn teeth(&self, knurl: &Knurl) -> Vec<[f64; 2]> {
        knurl::star(TEETH, self.diameter / 2.0, knurl.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JLC3DP's table, as printed: `(type, OD, ID, length, boss, hole depth, hole, boss
    /// depth, boss hole, wall)`. A `/` is `None`.
    #[allow(clippy::type_complexity)]
    const JLC3DP: &[(
        &str,
        f64,
        f64,
        f64,
        Option<f64>,
        f64,
        f64,
        Option<(f64, f64)>,
        f64,
    )] = &[
        (
            "TTH-M3*6.25-HD4.7",
            4.73,
            3.0,
            6.25,
            Some(4.7),
            7.0,
            4.0,
            Some((1.0, 4.7)),
            3.0,
        ),
        ("DPLK-M3", 4.5, 3.0, 5.8, None, 7.0, 3.9, None, 3.0),
        (
            "ELH1-M3*5.8*0.56-HD5.56",
            4.22,
            3.0,
            6.4,
            Some(5.6),
            7.0,
            3.8,
            Some((0.8, 5.6)),
            3.0,
        ),
        ("M3*4*3", 4.0, 3.0, 3.0, None, 5.0, 3.6, None, 3.0),
        ("M3*4*5", 4.0, 3.0, 5.0, None, 7.0, 3.6, None, 3.0),
        ("M4*5*4", 5.0, 4.0, 4.0, None, 6.0, 4.6, None, 3.0),
        ("M4*5*8", 5.0, 4.0, 8.0, None, 10.0, 4.6, None, 3.0),
        ("M5*6*5", 6.3, 5.0, 5.0, None, 7.0, 5.9, None, 3.0),
    ];

    #[test]
    fn rows_match_jlc3dp() {
        assert_eq!(JLC3DP.len(), ALL.len());
        for &(part, od, id, length, boss, depth, hole, step, wall) in JLC3DP {
            let row = find(part).unwrap_or_else(|| panic!("{part} is not a row"));
            assert_eq!(
                (row.diameter, row.major, row.hole_depth, row.hole),
                (od, id, depth, hole),
                "{part}"
            );
            assert_eq!(row.thread, format!("M{id}"), "{part}");
            // Only ELH1's length differs from its drawing, by the table's rounding.
            assert!((row.length - length).abs() < 0.05, "{part}");
            assert_eq!(row.counterbore.map(|s| (s.depth, s.diameter)), step);
            assert_eq!(row.counterbore.map(|s| s.diameter), boss, "{part}");
            assert_eq!(wall, WALL);
        }
    }

    /// The hole drawings print the whole depth of the two stepped holes: 8.00 and 7.80.
    #[test]
    fn a_counterbore_adds_its_depth_to_the_hole() {
        let depth = |part| find(part).unwrap().total_depth();
        assert!((depth("TTH-M3*6.25-HD4.7") - 8.0).abs() < 1e-9);
        assert!((depth("ELH1-M3*5.8*0.56-HD5.56") - 7.8).abs() < 1e-9);
        assert_eq!(depth("M3*4*3"), 5.0);
        for insert in &ALL {
            assert!(insert.total_depth() > insert.length + 1.0, "{insert:?}");
        }
    }

    #[test]
    fn every_shape_reaches_its_drawn_size_and_stays_outside_its_thread() {
        for insert in &ALL {
            let shape = insert.shape();
            let crest = insert.diameter / 2.0;
            assert_eq!(shape.core[0], [0.0, 0.0]);
            assert_eq!(*shape.core.last().unwrap(), [0.0, insert.length]);
            for pair in shape.core.windows(2) {
                assert!(pair[1][1] >= pair[0][1], "{}: depth goes back", insert.part);
                assert_ne!(pair[0], pair[1], "{}", insert.part);
            }
            // Every point off the axis leaves metal around the thread.
            for [radius, _] in &shape.core[1..shape.core.len() - 1] {
                assert!(*radius >= insert.major / 2.0 + 0.2, "{}", insert.part);
            }
            for knurl in &shape.knurls {
                assert!(knurl.root < crest && knurl.from_face >= 0.0);
                assert!(knurl.from_face + knurl.length <= insert.length + 1e-9);
                assert_eq!(insert.teeth(knurl).len(), 2 * TEETH);
            }
            let widest = shape.core.iter().map(|p| p[0]).fold(0.0, f64::max);
            let knurled = !shape.knurls.is_empty();
            assert!(widest >= crest || knurled, "{}", insert.part);
            assert_eq!(
                shape.slot.is_some(),
                matches!(insert.form, Form::SlottedBarbs | Form::SlottedFlange)
            );
        }
    }

    #[test]
    fn labels_carry_the_name_an_order_quotes() {
        let mut ids = std::collections::BTreeSet::new();
        for insert in &ALL {
            assert!(insert.label.contains(&format!("({})", insert.part)));
            assert!(ids.insert(insert.id));
            assert_eq!(find(&insert.part.to_lowercase()), Some(insert));
        }
        assert!(find(DEFAULT_PART).is_some());
        assert!(find("M3 × 5.7").is_none());
    }
}
