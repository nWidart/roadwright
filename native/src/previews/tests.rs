use super::*;
use crate::*;
use sim_wasm::Sim;

fn town(name: &str) -> (Arc<Game>, Sim) {
    let game = classic_town(Some(name.into())).unwrap();
    game.unlock_tools();
    let web = Sim::from_bytes(&game.save()).unwrap();
    (game, web)
}

fn street(game: &Game, from: (f32, f32), to: (f32, f32)) -> StreetPreview {
    game.preview_street(from.0, from.1, to.0, to.1, 6., StreetShape::Straight)
        .unwrap()
}

#[test]
fn a_street_shows_its_surface_ruler_and_words_with_orbit_off() {
    let game = classic_town(None).unwrap();
    let plan = street(&game, (400., 500.), (520., 500.));
    assert!(plan.heights.is_empty());
    let done = plan.finished.unwrap();
    let [road] = &done.roads[..] else { panic!() };
    assert_eq!(road.points, plan.line);
    assert_eq!(road.heights, vec![0.; road.points.len() / 2]);
    assert_eq!((road.width, road.backward, road.strip), (7., 1, false));
    assert_eq!(road.outline, PLAN);
    assert_eq!(road.speed, (30. / 3.6f64) as f32);
    assert!(road.sidewalk);
    // Eleven or twelve ticks over 120 m, on the right-hand edge. Every
    // fifth is long.
    let ticks = done.ruler.as_chunks::<6>().0;
    assert_eq!(ticks[0], [410., 503.5, 0., 1., 0., 0.]);
    let long: Vec<_> = ticks.iter().filter(|t| t[5] == 1.).map(|t| t[0]).collect();
    assert_eq!(long, [450., 500.]);
    assert_eq!(done.chips[0], "120 m");
    assert!(done.chips[1].starts_with('$'), "{:?}", done.chips);
    assert!(done.buildings.is_empty() && done.pass.is_empty());
}

#[test]
fn a_raised_street_names_its_levels_and_what_it_passes() {
    let (game, _) = town("river");
    let options = |level| StreetOptions {
        level,
        ..Default::default()
    };
    let start = |level| StreetStart {
        x: 400.,
        y: 700.,
        level,
    };
    let plan = |from, to| {
        let shape = StreetShape::Straight;
        game.plan_street(start(from), 640., 700., 6., shape, options(to))
            .unwrap()
    };
    let ramp = plan(0, 1);
    assert!(ramp.allowed, "{}", ramp.note);
    let done = ramp.finished.unwrap();
    assert_eq!(done.chips[0], "Ground → level 1");
    assert_eq!(done.level, 1);
    let heights = &done.roads[0].heights;
    assert_eq!((heights[0], *heights.last().unwrap()), (0., 1.));
    let ticks = done.ruler.as_chunks::<6>().0;
    assert!(ticks[0][4] < 0.1 && ticks[ticks.len() - 1][4] > 0.9);
    assert_eq!(plan(1, 1).finished.unwrap().chips[0], "Level 1");
}

#[test]
fn a_refusal_says_what_to_do_about_it() {
    assert_eq!(
        correction("Too steep. A ramp needs 80 m".into()),
        "Too steep. A ramp needs 80 m · Extend the ramp or lower the height change"
    );
    assert_eq!(correction("Too dear".into()), "Too dear");
}

#[test]
fn the_price_follows_the_length() {
    let mut sim = Sim::new();
    let words = |chips: &[&str]| chips.iter().map(|c| c.to_string()).collect();
    let mut say = |chips, cost| priced(&mut sim, words(chips), cost).join(" · ");
    assert_eq!(
        say(&["Junction", "120 m", "90°"], 1240),
        "Junction · 120 m · $1,240 · +$15/day upkeep · 90°"
    );
    assert_eq!(
        say(&["300 m of road", "x"], -90),
        "300 m of road · +$90 · x"
    );
    assert_eq!(say(&["Add lane"], 0), "Add lane");
    assert_eq!(say(&["1 m wide"], 5), "1 m wide · $5");
    assert_eq!(thousands(1234567), "1,234,567");
}

// The web stopped pulling buildings down for a street in #82. It shows
// which are in the way, and says to move them. The phones do the same.
#[test]
fn a_street_through_a_home_is_refused_and_shows_the_home() {
    let (game, mut web) = town("river");
    let before = game.save();
    let count = web.buildings().len();
    let plan = street(&game, (75., 305.), (130., 305.));
    let speed = 30. / 3.6;
    web.road_click(75., 305., 0.5, true, true, speed);
    web.road_preview(130., 305., 6., true, true, speed);
    assert!(!web.preview_buildable() && !plan.allowed);
    let done = plan.finished.unwrap();
    let [home] = &done.buildings[..] else {
        panic!("{:?}", done.buildings)
    };
    assert_eq!(home.effect, BuildingEffect::Removed);
    let standing = web.building_at(home.x, home.y);
    assert_eq!(
        standing[..5],
        [home.x, home.y, home.facing, home.width, home.depth]
    );
    assert_eq!(done.chips, [web.preview_note()]);
    assert!(web.preview_note().starts_with("Buildings in the way."));
    assert_eq!(done.roads[0].outline, REFUSED);
    assert!(!web.road_click(130., 305., 6., true, true, speed));
    assert!(!game.build_street(plan.id));
    assert_eq!(web.buildings().len(), count);
    assert_eq!(game.save(), before);
}

#[test]
fn layouts_carry_the_surface_of_every_road() {
    let (game, _) = town("river");
    let lay = |index| game.preview_layout(index, 700., 700., 6., 0.).unwrap();
    let ring = lay(2);
    let done = ring.finished.unwrap();
    assert_eq!(done.roads.len(), 1);
    assert_eq!(done.roads[0].points.len(), 2 * 97);
    assert!(!done.roads[0].sidewalk && !done.roads[0].shoulder);
    assert!(lay(0).finished.unwrap().roads[0].shoulder);
    let diamond = lay(3);
    let done = diamond.finished.unwrap();
    assert_eq!(done.roads.len(), diamond.roads.len());
    for (road, old) in done.roads.iter().zip(&diamond.roads) {
        assert_eq!((&road.points, road.width), (&old.points, old.width));
        assert_eq!(road.heights[0], old.from_level);
        assert_eq!(road.heights[road.heights.len() - 1], old.to_level);
        assert!(road.speed > 0.);
    }
    if diamond.allowed {
        assert_eq!(done.chips[0], "Diamond");
    }
}

#[test]
fn edits_and_pastes_carry_the_same_record() {
    let mut sim = Sim::new();
    sim.set_free_build(true);
    sim.unlock_everything();
    sim.road_click(400., 500., 6., false, true, 50. / 3.6);
    assert!(sim.road_click(700., 500., 6., false, true, 50. / 3.6));
    sim.road_stop();
    let game = Game::with(sim);
    assert!(game.select_road(1, false));
    let change = |edit| game.change_road(edit, 6., false).unwrap().finished;
    let upgrade = change(RoadEdit::Upgrade {
        path: vec![450., 500., 650., 500.],
    })
    .unwrap();
    assert_eq!(upgrade.roads.len(), 1);
    assert_eq!(upgrade.roads[0].width, road_catalogue()[1].width);
    let bend = change(RoadEdit::Reshape {
        a: 550.,
        b: 500.,
        x: 550.,
        y: 560.,
    })
    .unwrap();
    assert!(!bend.roads.is_empty());
    let lane = |x, bus| {
        change(RoadEdit::Lane {
            a: 480.,
            b: 503.,
            x,
            y: 503.,
            bus,
        })
        .unwrap()
    };
    let start = lane(480., false);
    assert_eq!(start.chips, ["Choose where the lane starts"]);
    assert!(start.roads.is_empty() && start.slips.len() == 1);
    let added = lane(600., false);
    assert!(added.roads[0].strip && added.roads[0].speed > 0.);
    assert!(added.chips[0].starts_with("Add lane"), "{:?}", added.chips);
    let bus = lane(600., true);
    assert_eq!(bus.bus_lanes[0].colour, BUS_SIGN);
    assert!(bus.roads.is_empty() && bus.bus_lanes[0].points.len() >= 4);
    let beside = game.preview_parallel(550., 560., 60.).unwrap();
    assert_eq!(beside.finished.unwrap().roads.len(), beside.roads.len());

    let area = game
        .preview_clipboard(ClipboardTarget::Box {
            ax: 380.,
            ay: 480.,
            bx: 720.,
            by: 520.,
            roads: true,
            buildings: true,
        })
        .unwrap();
    assert!(area.finished.is_none());
    assert!(game.take_area(area.id, false));
    let paste = game
        .preview_clipboard(ClipboardTarget::Paste { x: 550., y: 800. })
        .unwrap();
    let done = paste.finished.unwrap();
    assert_eq!(done.roads.len(), paste.roads.len());
    assert!(paste.allowed && done.chips[0] == "Tap Paste to confirm");
}

#[test]
fn aiming_says_what_the_start_joins() {
    let (game, _) = town("river");
    let aim = |x| {
        let target = game.street_target(x, 400., 6.).unwrap();
        target.finished.unwrap().chips
    };
    assert_eq!(aim(130.), ["Snaps to road"]);
    assert_eq!(aim(250.), ["Choose dry land"]);
}
