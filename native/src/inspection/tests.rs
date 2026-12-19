use super::*;
use crate::{StreetShape, classic_town};

fn point(x: f32, y: f32) -> InspectionRequest {
    InspectionRequest::Map { x, y, reach: 16. }
}

#[test]
fn picking_is_read_only_and_an_empty_or_invalid_tap_clears_the_selection() {
    let game = classic_town(Some("river".into())).unwrap();
    let before = game.save();
    let road = game.inspect(point(130., 400.)).unwrap();
    let selected = road.road.unwrap();
    assert_eq!(
        selected.road,
        game.road_removal(130., 400., 16.).unwrap().road
    );
    assert_eq!(
        game.inspect(InspectionRequest::Refresh)
            .unwrap()
            .road
            .unwrap()
            .road,
        selected.road
    );
    assert!(road.note.starts_with("Road traffic\n"));
    assert!(road.route.len() >= 4 && road.marks.is_empty() && road.vehicle.is_none());
    assert!(game.inspect(point(250., 400.)).is_none());
    assert!(game.inspect(InspectionRequest::Refresh).is_none());

    let building = game.inspect(point(115., 305.)).unwrap();
    assert!(building.road.is_none());
    assert!(building.report.contains("\"needs\""));
    assert!(building.route.is_empty());
    assert!(game.inspect(point(f32::NAN, 305.)).is_none());
    assert!(game.inspect(InspectionRequest::Refresh).is_none());
    assert_eq!(before, game.save());
}

#[test]
fn a_delivery_has_a_route_and_expires_instead_of_following_the_next_truck() {
    let game = classic_town(Some("freight".into())).unwrap();
    for y in [300., 520.] {
        let plan = game
            .preview_street(160., y, 530., y, 4., StreetShape::Straight)
            .unwrap();
        assert!(plan.allowed && game.build_street(plan.id));
    }
    for _ in 0..720 {
        let frame = game.advance(10);
        let Some((index, row)) = frame
            .positions
            .as_chunks::<5>()
            .0
            .iter()
            .enumerate()
            .find(|(_, v)| v[4] == 2.)
        else {
            continue;
        };
        let request = point(row[0] - 4. * row[2].cos(), row[1] - 4. * row[2].sin());
        let Some(truck) = game.inspect(request) else {
            continue;
        };
        if !truck.note.contains("Freight truck") {
            continue;
        }
        assert_eq!(truck.vehicle, Some(index as u32));
        assert!(truck.route.len() >= 4);
        game.advance(3000);
        assert!(game.inspect(InspectionRequest::Refresh).is_none());
        return;
    }
    panic!("no freight to inspect");
}

#[test]
fn the_ring_stays_with_a_commuter_until_they_reach_work() {
    let game = classic_town(Some("river".into())).unwrap();
    let plan = game
        .preview_street(130., 400., 370., 400., 4., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(plan.id));
    let frame = game.advance(449);
    let [x, y, ..] = frame.positions[..] else {
        panic!("no commuter on the bridge");
    };
    let driver = game.inspect(point(x, y)).unwrap();
    assert!(driver.note.contains("Driving to work"));
    assert_eq!(driver.vehicle, Some(0));
    for _ in 0..100 {
        let frame = game.advance(10);
        let picked = game.inspect(InspectionRequest::Refresh).unwrap();
        assert_eq!(driver.note.lines().next(), picked.note.lines().next());
        let marks = picked.marks.as_chunks::<3>().0;
        let &[x, y, kind] = marks.last().unwrap();
        assert_eq!(kind, 0.);
        if let Some(row) = picked.vehicle {
            let at = row as usize * 5;
            assert_eq!(frame.positions[at..at + 2], [x, y]);
        } else {
            assert!(picked.route.is_empty() && picked.note.contains("At work"));
            assert!(marks.contains(&[x, y, 2.]));
            return;
        }
    }
    panic!("commuter did not reach work");
}
