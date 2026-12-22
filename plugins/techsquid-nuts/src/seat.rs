//! A pocketed nut follows the bolt-hole end at the pocket floor. The pocket wall
//! supplies its turn, so moving or rotating the source sketch carries the hex too.

use fasteners::metric::number;
use fasteners::seat::{dot, near, same, unique, Body, Faces, Seat};
use plugin_kit::{Placement, Runner};

use crate::nut::Pocket;

/// Take persistent names from the actual faces. Require a complete, centered
/// pocket; a missing or ambiguous seat must not silently leave a loose nut.
pub fn find_all<R: Runner>(
    r: &mut R,
    bodies: &[String],
    places: &[Placement],
    pocket: &Pocket,
    major: f64,
) -> Result<Vec<Seat>, String> {
    let radius = fasteners::clearance::medium(major)
        .ok_or("placement: the pocket has no bolt clearance size")?
        / 2.0;
    let faces = Faces::read_all(r, bodies, places, true)?;
    places
        .iter()
        .map(|place| find(&faces, place, pocket, radius))
        .collect()
}

fn find(
    bodies: &[(Body, Faces)],
    place: &Placement,
    pocket: &Pocket,
    radius: f64,
) -> Result<Seat, String> {
    let wall_center = std::array::from_fn(|i| {
        place.point[i] + place.normal[i] * pocket.depth / 2.0
            - place.y_dir[i] * pocket.across_flats / 2.0
    });
    let mut found = None;
    // With no body around the seat, the pocket went out through the far side of the part.
    let (mut any_wall, mut any_floor) = (bodies.is_empty(), false);
    for (body, faces) in bodies {
        let floor = unique(faces.faces.iter().filter(|f| {
            f.plane_normal.is_some_and(|n| same(n, place.normal)) && same(f.centroid, place.point)
        }));
        let wall = unique(faces.faces.iter().filter(|f| {
            f.plane_normal.is_some_and(|n| same(n, place.y_dir)) && same(f.centroid, wall_center)
        }));
        let bore = faces.nearest_wall(place, |c| near(c.radius, radius));
        // In a part thinner than the pocket the wall is there, but shorter.
        any_wall |= faces.faces.iter().any(|f| {
            let off = std::array::from_fn(|i| f.centroid[i] - place.point[i]);
            f.plane_normal.is_some_and(|n| same(n, place.y_dir))
                && near(dot(off, place.x_dir), 0.0)
                && near(dot(off, place.y_dir), -pocket.across_flats / 2.0)
        });
        any_floor |= floor.is_some();
        if let (Some(floor), Some(wall), Some(bore)) = (floor, wall, bore) {
            if found.is_some() {
                return Err("placement: more than one part has this nut seat".into());
            }
            found = Some(Seat::Hole {
                body: body.clone(),
                end: floor.name.clone(),
                bore: bore.name.clone(),
                turn: Some(wall.name.clone()),
            });
        }
    }
    found.ok_or_else(|| {
        let depth = number(pocket.depth);
        let hole = number(2.0 * radius);
        match (any_floor, any_wall) {
            (true, true) => format!(
                "placement: the {hole} mm bolt hole under this pocket has no wall of its own, as over a wider hole; pick a point on solid material"
            ),
            (false, true) => format!(
                "placement: the pocket is {depth} mm deep and leaves no floor for the nut here; the part has to be thicker than that, and a hole already there narrower than the nut"
            ),
            _ => "placement: the pocket breaks out of the part or into another cut here, so it can't hold the nut; move the point clear of edges and other cuts".into(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pocket() -> Pocket {
        crate::nut::parse(&json!({"size": "M6", "create": "Nut and pocket"}))
            .unwrap()
            .pocket
            .unwrap()
    }

    fn faces() -> Faces {
        serde_json::from_value(json!({"faces": [
            {"name": "floor", "centroid": [0, 0, 0], "plane_normal": [0, 0, 1]},
            {"name": "wall", "centroid": [0, -5.2, 2.6], "plane_normal": [0, 1, 0]},
            {"name": "bore", "centroid": [0, 0, -2],
             "cylinder": {"origin": [0, 0, -100], "axis": [0, 0, -1], "radius": 3.3}},
        ]}))
        .unwrap()
    }

    #[test]
    fn a_missing_or_ambiguous_face_does_not_leave_a_loose_nut() {
        for index in 0..3 {
            let mut missing = faces();
            missing.faces.remove(index);
            assert!(find(
                &[(
                    Body {
                        definition: "Plate".into(),
                        path: vec![]
                    },
                    missing
                )],
                &Placement::on_origin(),
                &pocket(),
                3.3
            )
            .is_err());
            let mut ambiguous = faces();
            ambiguous.faces.push(faces().faces.remove(index));
            assert!(find(
                &[(
                    Body {
                        definition: "Plate".into(),
                        path: vec![]
                    },
                    ambiguous
                )],
                &Placement::on_origin(),
                &pocket(),
                3.3
            )
            .is_err());
        }
        assert!(find(
            &[
                (
                    Body {
                        definition: "A".into(),
                        path: vec![]
                    },
                    faces()
                ),
                (
                    Body {
                        definition: "B".into(),
                        path: vec![]
                    },
                    faces()
                )
            ],
            &Placement::on_origin(),
            &pocket(),
            3.3
        )
        .is_err());
    }

    fn seat_in(faces: Faces) -> Result<Seat, String> {
        let body = Body {
            definition: "Plate".into(),
            path: vec![],
        };
        find(&[(body, faces)], &Placement::on_origin(), &pocket(), 3.3)
    }

    /// The bolt hole through a hollow box has a wall in each side of it.
    #[test]
    fn a_hollow_part_seats_the_nut_on_the_nearest_wall_of_its_bolt_hole() {
        let mut hollow = faces();
        let mut far = faces().faces.remove(2);
        far.name = "far bore".into();
        far.centroid = [0.0, 0.0, -40.0];
        hollow.faces.insert(0, far);
        let Ok(Seat::Hole { bore, .. }) = seat_in(hollow) else {
            panic!("no seat")
        };
        assert_eq!(bore, "bore");
    }

    #[test]
    fn a_seat_that_is_missing_says_which_part_of_it() {
        for (index, reason) in [
            (0, "leaves no floor"),
            (1, "breaks out of the part"),
            (2, "6.6 mm bolt hole"),
        ] {
            let mut missing = faces();
            missing.faces.remove(index);
            let err = seat_in(missing).err().unwrap();
            assert!(
                err.starts_with("placement: ") && err.contains(reason),
                "{err}"
            );
        }
    }

    #[test]
    fn a_part_thinner_than_the_pocket_leaves_no_floor() {
        // The seat is below the part, so no body was read there.
        let err = find(&[], &Placement::on_origin(), &pocket(), 3.3)
            .err()
            .unwrap();
        assert!(err.contains("leaves no floor"), "{err}");
    }

    #[test]
    fn the_hole_axis_and_size_must_match_the_seat() {
        let mut wrong_axis = faces();
        wrong_axis.faces[2].cylinder.as_mut().unwrap().origin[0] = 1.0;
        assert!(find(
            &[(
                Body {
                    definition: "Plate".into(),
                    path: vec![]
                },
                wrong_axis
            )],
            &Placement::on_origin(),
            &pocket(),
            3.3
        )
        .is_err());
        assert!(find(
            &[(
                Body {
                    definition: "Plate".into(),
                    path: vec![]
                },
                faces()
            )],
            &Placement::on_origin(),
            &pocket(),
            4.5
        )
        .is_err());
    }
}
