use super::*;
use crate::Sim;

fn street() -> Game {
    let mut sim = Sim::new();
    sim.road_click(400., 500., 6., true, true, 8.);
    assert!(sim.road_click(560., 500., 6., true, true, 8.));
    sim.road_stop();
    assert!(sim.build_place(480., 516., 0));
    assert!(sim.build_end());
    sim.restore_designs(&[123456]);
    Game::with(sim)
}

fn region(roads: bool, buildings: bool) -> ClipboardTarget {
    ClipboardTarget::Box {
        ax: 595.,
        ay: 560.,
        bx: 390.,
        by: 490.,
        roads,
        buildings,
    }
}

fn paste(y: f32) -> ClipboardTarget {
    ClipboardTarget::Paste { x: 480., y }
}

#[test]
fn filters_keep_counts_and_only_the_latest_selection_can_be_cut() {
    let game = street();
    let before = game.save();
    assert!(game.preview_clipboard(paste(600.)).is_none());
    let both = game.preview_clipboard(region(true, true)).unwrap();
    let homes = game.preview_clipboard(region(false, true)).unwrap();
    assert_eq!((homes.segments, homes.buildings), (1, 1));
    assert!(homes.roads.is_empty() && homes.plots.len() == 1);
    assert!(!game.take_area(both.id, true));
    game.cancel_street();
    assert!(!game.take_area(homes.id, true));
    let none = game.preview_clipboard(region(false, false)).unwrap();
    assert!(!none.allowed && !game.take_area(none.id, true));
    let roads = game.preview_clipboard(region(true, false)).unwrap();
    assert!(roads.roads.len() == 1 && roads.plots.is_empty());
    assert!(game.take_area(roads.id, false));
    assert!(!game.take_area(roads.id, true));
    assert_eq!(game.save(), before);
    let valid = game.preview_clipboard(paste(610.)).unwrap();
    assert!(valid.allowed && valid.plots.is_empty());
    assert!(game.preview_clipboard(paste(f32::NAN)).is_none());
    assert!(!game.place_area(valid.id));
    let blocked = game.preview_clipboard(paste(500.)).unwrap();
    assert!(!blocked.allowed && !blocked.note.is_empty());
    assert!(!game.place_area(blocked.id));
    assert_eq!(game.save(), before);
    assert!(game.preview_clipboard(paste(610.)).unwrap().allowed);
}

#[test]
fn mixed_cut_and_repeated_pastes_keep_designs_and_balance() {
    let game = street();
    let money = game.advance(0).budget;
    let both = game.preview_clipboard(region(true, true)).unwrap();
    assert!(both.cost < 0);
    assert_eq!(both.plots[0].design, 123456);
    assert!(game.take_area(both.id, true));
    assert!(game.map().roads.is_empty() && game.designs().is_empty());
    let refunded = money - both.cost;
    assert_eq!(game.advance(0).budget, refunded);
    assert!(game.undo());
    assert_eq!(game.designs(), [123456]);
    assert_eq!(game.advance(0).budget, money);
    assert!(game.redo());
    for y in [510., 610.] {
        let at = game.preview_clipboard(paste(y)).unwrap();
        assert!(at.allowed && at.cost > 0, "{}", at.note);
        assert_eq!((at.roads.len(), at.plots.len()), (1, 1));
        assert_eq!(at.plots[0].design, 123456);
        let budget = game.advance(0).budget;
        assert!(game.place_area(at.id));
        assert!(!game.place_area(at.id));
        assert_eq!(game.advance(0).budget, budget - at.cost);
        assert!(game.undo());
        assert_eq!(game.advance(0).budget, budget);
        assert!(game.redo());
    }
    assert_eq!(game.designs(), [123456, 123456]);
    let reopened = crate::restore(game.save()).unwrap();
    assert!(reopened.preview_clipboard(paste(710.)).is_none());
}

#[test]
fn buildings_only_cut_returns_a_card_and_a_failed_paste_keeps_it() {
    let game = street();
    let remaining = || game.building_catalogue()[0].remaining.unwrap();
    let cards = remaining();
    let roads = game.map().roads;
    let selected = game.preview_clipboard(region(false, true)).unwrap();
    assert_eq!(selected.cost, 0);
    assert!(game.take_area(selected.id, true));
    assert_eq!(game.map().roads, roads);
    assert_eq!(remaining(), cards + 1);
    let far = game.preview_clipboard(paste(710.)).unwrap();
    assert!(!far.allowed && !game.place_area(far.id));
    assert_eq!(remaining(), cards + 1);
    let beside = game.preview_clipboard(paste(516.)).unwrap();
    assert!(beside.roads.is_empty() && beside.plots.len() == 1);
    assert!(game.place_area(beside.id));
    assert_eq!(remaining(), cards);
    assert_eq!(game.designs(), [123456]);
    assert!(game.undo());
    assert_eq!(remaining(), cards + 1);
    assert!(game.undo());
    assert_eq!(remaining(), cards);
    assert_eq!(game.designs(), [123456]);
}
