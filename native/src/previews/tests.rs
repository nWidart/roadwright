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
    assert_eq!(done.chips, [plan.note]);
    assert!(!done.chips[0].contains("Look"));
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
    // The road costs nothing here, and there is nothing to click.
    assert_eq!(bend.chips, Vec::<String>::new());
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

/// A street with two homes along it.
fn homes() -> Game {
    let mut sim = Sim::new();
    sim.set_free_build(true);
    sim.unlock_everything();
    sim.set_deck_enabled(false);
    sim.road_click(400., 500., 6., false, true, 50. / 3.6);
    assert!(sim.road_click(700., 500., 6., false, true, 50. / 3.6));
    sim.road_stop();
    let game = Game::with(sim);
    assert!(game.building_site(520., 520., 0, None, true).allowed);
    assert!(game.building_site(580., 520., 0, None, true).allowed);
    game
}

#[test]
fn an_added_lane_says_which_buildings_it_moves() {
    let game = homes();
    let plan = |bus| {
        let edit = RoadEdit::Lane {
            a: 440.,
            b: 503.,
            x: 660.,
            y: 503.,
            bus,
        };
        game.change_road(edit, 6., false).unwrap()
    };
    let lane = plan(false);
    assert!(lane.allowed, "{}", lane.note);
    let chips = lane.finished.unwrap().chips;
    let effects = ["2 buildings moved back", "2 buildings made noisy"];
    assert!(lane.note.ends_with(&effects.join(" · ")), "{}", lane.note);
    assert_eq!(chips[chips.len() - 2..], effects);
    // The note of a bus lane names them already.
    let said = plan(true).finished.unwrap().chips.concat();
    assert!(said.matches("moved back").count() < 2, "{said}");
}

#[test]
fn a_paste_tints_every_new_building_by_the_final_answer() {
    let game = homes();
    let copy = |roads| {
        let area = game
            .preview_clipboard(ClipboardTarget::Box {
                ax: 380.,
                ay: 450.,
                bx: 720.,
                by: 560.,
                roads,
                buildings: true,
            })
            .unwrap();
        assert!(game.take_area(area.id, false));
    };
    let paste = || {
        let target = ClipboardTarget::Paste { x: 550., y: 800. };
        let paste = game.preview_clipboard(target).unwrap();
        (paste.allowed, paste.finished.unwrap())
    };
    let looks = |done: &FinishedPlan| -> Vec<_> {
        let looks = done.buildings.iter().map(|b| (b.effect, b.colour));
        looks.collect()
    };
    copy(true);
    let (allowed, done) = paste();
    assert!(allowed);
    assert_eq!(looks(&done), [(BuildingEffect::Pasted, BUILDABLE); 2]);
    {
        let sim = &mut game.0.lock().unwrap().sim;
        sim.set_free_build(false);
        let money = sim.budget();
        sim.add_budget(-money);
    }
    let (allowed, done) = paste();
    assert!(!allowed, "{:?}", done.chips);
    assert_eq!(looks(&done), [(BuildingEffect::Pasted, REFUSED); 2]);
}

#[test]
fn a_paste_of_buildings_alone_is_shown_too() {
    let game = homes();
    let area = game
        .preview_clipboard(ClipboardTarget::Box {
            ax: 380.,
            ay: 450.,
            bx: 720.,
            by: 560.,
            roads: false,
            buildings: true,
        })
        .unwrap();
    assert!(game.take_area(area.id, false));
    let target = ClipboardTarget::Paste { x: 550., y: 800. };
    let paste = game.preview_clipboard(target).unwrap();
    assert!(!paste.plots.is_empty());
    let done = paste.finished.unwrap();
    assert!(done.roads.is_empty());
    assert_eq!(done.buildings.len(), paste.plots.len());
}

#[test]
fn the_moving_end_has_a_bar_as_wide_as_the_road_and_no_mark() {
    let game = classic_town(None).unwrap();
    let done = street(&game, (400., 500.), (520., 500.)).finished.unwrap();
    // The start keeps its ring.
    assert_eq!(done.marks, [400., 500., 0., 0.]);
    let bar = done.width_bar.unwrap();
    assert_eq!((bar.x, bar.y, bar.width), (520., 503.5, 7.));
    assert_eq!((bar.out_x, bar.out_y, bar.height), (0., -1., 0.));
    // With traffic the other way the line starts at the finger.
    let bar = width_bar(&[520., 500., 400., 500.], 7., 1., true).unwrap();
    assert_eq!((bar.x, bar.y, bar.out_y), (520., 503.5, -1.));
    assert_eq!(width_bar(&[1., 1., 1., 1.], 7., 0., false), None);
    // An end on a road keeps its dot and needs no bar.
    let (game, _) = town("river");
    let done = street(&game, (200., 400.), (130., 400.)).finished.unwrap();
    assert_eq!(done.width_bar, None);
    assert!(done.marks.as_chunks::<4>().0.iter().any(|m| m[2] == 2.));
}

#[test]
fn an_end_on_a_slip_road_has_only_the_bar_of_the_lane() {
    let game = homes();
    assert!(game.select_road(3, false));
    let plan = game
        .plan_street(
            StreetStart {
                x: 500.,
                y: 504.,
                level: 0,
            },
            620.,
            590.,
            6.,
            StreetShape::Follow,
            StreetOptions::default(),
        )
        .unwrap();
    let starts = (plan.marks[0], plan.marks[1]);
    let done = plan.finished.unwrap();
    assert_eq!((done.slips[0].x, done.slips[0].y), starts);
    let marks = done.marks.as_chunks::<4>().0;
    assert!(marks.iter().all(|m| (m[0], m[1]) != starts), "{marks:?}");
}

/// The layout on the first spot that can take it.
fn layout(game: &Game, index: u32) -> LayoutPreview {
    let spots = (0..400).map(|i| {
        (
            (i % 20) as f32 * 100. - 1000.,
            (i / 20) as f32 * 100. - 500.,
        )
    });
    let mut plans = spots.filter_map(|(x, y)| game.preview_layout(index, x, y, 6., 0.));
    plans.find(|plan| plan.allowed).unwrap()
}

#[test]
fn every_priced_plan_says_its_upkeep() {
    let game = homes();
    {
        let sim = &mut game.0.lock().unwrap().sim;
        sim.set_free_build(false);
        sim.add_budget(1_000_000);
    }
    // The first roads of a town are cheap to keep. Pass that point.
    let first = street(&game, (400., 800.), (700., 800.));
    assert!(game.build_street(first.id));
    let mut seen = 0;
    let mut check = |name: &str, cost: i32, upkeep: i32, plan: Option<FinishedPlan>| {
        let chips = plan.unwrap().chips;
        let price = format!("${}", thousands(cost as u32));
        let at = chips.iter().position(|chip| *chip == price);
        let at = at.unwrap_or_else(|| panic!("{name}: {chips:?}"));
        let said: Vec<_> = chips.iter().filter(|c| c.contains("upkeep")).collect();
        assert!(upkeep > 0, "{name}: {cost}");
        let daily = format!("+${}/day upkeep", thousands(upkeep as u32));
        assert_eq!(said, [&daily], "{name}");
        assert_eq!(chips[at + 1], daily, "{name}: {chips:?}");
        seen += 1;
    };
    let plan = street(&game, (400., 700.), (700., 700.));
    check("street", plan.cost, plan.upkeep, plan.finished);
    let lane = RoadEdit::Lane {
        a: 440.,
        b: 503.,
        x: 660.,
        y: 503.,
        bus: false,
    };
    let path = vec![450., 500., 650., 500.];
    assert!(game.select_road(1, false));
    for (name, edit) in [("lane", lane), ("upgrade", RoadEdit::Upgrade { path })] {
        let plan = game.change_road(edit, 6., false).unwrap();
        check(name, plan.cost, plan.upkeep, plan.finished);
    }
    let plan = game.preview_parallel(550., 440., 60.).unwrap();
    check("parallel", plan.cost, plan.upkeep, plan.finished);
    for (index, name) in [(0, "ring"), (3, "interchange")] {
        let plan = layout(&game, index);
        check(name, plan.cost, plan.upkeep, plan.finished);
    }
    let area = ClipboardTarget::Box {
        ax: 380.,
        ay: 450.,
        bx: 720.,
        by: 560.,
        roads: true,
        buildings: true,
    };
    let area = game.preview_clipboard(area).unwrap();
    assert!(game.take_area(area.id, false));
    let target = ClipboardTarget::Paste { x: 550., y: 900. };
    let plan = game.preview_clipboard(target).unwrap();
    check("paste", plan.cost, plan.upkeep, plan.finished);
    assert_eq!(seen, 7);
}
