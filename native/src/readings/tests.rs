use super::*;
use crate::{BusEdit, classic_town};

const LAYERS: [ReadingLayer; 10] = [
    ReadingLayer::None,
    ReadingLayer::Demand,
    ReadingLayer::Traffic,
    ReadingLayer::Congestion,
    ReadingLayer::Usage,
    ReadingLayer::Logistics,
    ReadingLayer::Access,
    ReadingLayer::Noise,
    ReadingLayer::Air,
    ReadingLayer::Mood,
];

/// The first building of a town and a point on its first road.
fn places(sim: &Sim) -> ((f32, f32), (f32, f32)) {
    let buildings = sim.buildings();
    let road = sim.road_line(sim.road_ids()[0]);
    let part = |i: usize| road[i] + 0.3 * (road[i + 2] - road[i]);
    ((buildings[0], buildings[1]), (part(0), part(1)))
}

#[test]
fn every_layer_reads_a_building_and_a_road_as_the_web_does() {
    let game = classic_town(Some("peak".into())).unwrap();
    let web = Sim::from_bytes(&game.save()).unwrap();
    let ((x, y), (a, b)) = places(&web);
    for layer in LAYERS {
        let building = game.map_reading(x, y, 2., layer).unwrap();
        assert_eq!(building.kind, ReadingKind::Building);
        assert_eq!(building.line.len(), 8);
        let raw: Value = serde_json::from_str(&web.building_hover(x, y, layer.key())).unwrap();
        assert_eq!(building.title, raw["title"]);
        if layer != ReadingLayer::Demand {
            assert_eq!(building.detail, raw["detail"]);
            assert_eq!(building.status, raw["status"]);
        }
        let road = game.map_reading(a, b, 2., layer).unwrap();
        let raw: Value = serde_json::from_str(&web.street_hover(a, b, 3., layer.key())).unwrap();
        assert_eq!(
            (road.title, road.status),
            (text(&raw["title"]), text(&raw["status"]))
        );
        assert_eq!(road.line, floats(&raw["line"]));
    }
    assert_eq!(game.map_reading(9000., 9000., 2., ReadingLayer::None), None);
    assert_eq!(game.map_reading(x, y, 0., ReadingLayer::None), None);
    assert_eq!(game.map_reading(f32::NAN, y, 2., ReadingLayer::None), None);
}

#[test]
fn the_demand_layer_counts_the_workers_of_the_building() {
    let game = classic_town(Some("peak".into())).unwrap();
    game.advance(600);
    let web = Sim::from_bytes(&game.save()).unwrap();
    let rows = web.bus_demand();
    let home = rows[0];
    let count = rows
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|r| r[0] == home)
        .count();
    let at = 6 * home as usize;
    let buildings = web.buildings();
    let reading = game
        .map_reading(buildings[at], buildings[at + 1], 2., ReadingLayer::Demand)
        .unwrap();
    assert!(
        reading.detail.starts_with("Now · Walk "),
        "{}",
        reading.detail
    );
    // The town has no buses.
    assert_eq!(reading.status, format!("Bus reach · 0 of {count} workers"));
    assert_eq!(reading.tone, ReadingTone::Bad);
}

#[test]
fn a_shelter_tells_the_next_bus_and_who_waits() {
    let game = classic_town(Some("river".into())).unwrap();
    let place = game.change_bus(BusEdit::Place { x: 130., y: 360. });
    assert_eq!(place.problem, "");
    let shelter: Value = serde_json::from_str(&game.0.lock().unwrap().sim.bus_shelters()).unwrap();
    let (kerb, along) = (floats(&shelter[0]["kerb"]), floats(&shelter[0]["along"]));
    // A metre back from the kerb.
    let (x, y) = (kerb[0] + along[1], kerb[1] - along[0]);
    let read = |zoom| game.map_reading(x, y, zoom, ReadingLayer::None).unwrap();
    let empty = read(2.);
    assert_eq!(empty.kind, ReadingKind::Stop);
    assert_eq!(empty.detail, "Unassigned bus stop");
    assert_eq!(empty.status, "0 waiting");
    assert_eq!(empty.line.len(), 8);
    assert_ne!(read(0.4).kind, ReadingKind::Stop);
    let service = |periods| {
        game.change_bus(BusEdit::Service {
            id: 0,
            stops: vec![130., 360., 130., 460.],
            periods,
            interval: 10,
        })
    };
    assert_eq!(service(vec![0, 1]).problem, "");
    let next = read(2.);
    assert!(next.detail.contains(" → "), "{}", next.detail);
    assert!(next.status.ends_with(" waiting"), "{}", next.status);
    assert!(next.status.contains(" aboard · "), "{}", next.status);
    assert_eq!(
        game.change_bus(BusEdit::Pause {
            id: 1,
            paused: true
        })
        .problem,
        ""
    );
    assert!(
        read(2.).detail.ends_with(" · Paused"),
        "{}",
        read(2.).detail
    );
}

#[test]
fn a_line_that_rests_says_when_it_runs_again() {
    let periods = serde_json::json!([[0, 0], [6, 2], [22, 0]]);
    assert_eq!(resumes(&periods, 3.), "06:00");
    assert_eq!(resumes(&periods, 23.), "06:00");
}

#[test]
fn only_the_newest_road_keeps_the_same_words() {
    let notes = ["A", "B", "A"].map(String::from).to_vec();
    let shown = said_once(&[0., 1., 1., 2., 3., 0.1, 4., 5., 0.5], notes);
    let read: Vec<_> = shown
        .iter()
        .map(|n| (n.text.as_str(), n.x, n.opacity))
        .collect();
    assert_eq!(read, [("B", 2., 0.5), ("A", 4., 1.)]);
}

#[test]
fn a_ring_fills_as_ten_cars_stand_there() {
    let worst = [1., 2., 0., 89., 3., 4., 1., 300., 5., 6., 0., 900.];
    let rings = rings(&worst);
    let labels: Vec<_> = rings.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(
        labels,
        ["1 car held up", "5 cars held up", "15 cars held up"]
    );
    let shares: Vec<_> = rings.iter().map(|r| (r.share, r.colour)).collect();
    assert_eq!(shares[1..], [(0.5, 0xee4a3c), (1., 0xa3215a)]);
    assert_eq!(shares[0].1, 0xff9530);
    assert_eq!(
        (rings[1].rank, rings[1].name.as_str()),
        (2, "Second worst junction")
    );
    assert_eq!(rings[1].level, 1.);
}

#[test]
fn reading_the_map_leaves_the_town_alone() {
    let game = classic_town(Some("peak".into())).unwrap();
    game.advance(900);
    let before = game.save();
    let web = Sim::from_bytes(&before).unwrap();
    let rings = game.lost_time_rings();
    assert!(rings.len() <= 3);
    assert_eq!(rings.len(), web.worst_junctions(3).len() / 4);
    let notes = game.road_notes();
    assert_eq!((notes.least_zoom, notes.hide_while_building), (0.5, false));
    assert_eq!(game.save(), before);
}
