//! The clipboard belongs to the open town and stays out of saves and undo.

use super::{Shown, Sim, angle};
use glam::Vec2;
use sim::clipboard::{Paste, Selection};
use sim::editor;
use sim::graph::{Edit, Segment};
use sim::town::Site;
use wasm_bindgen::prelude::*;

impl Shown {
    fn street(&mut self, road: &Segment, offset: Vec2) {
        self.styles
            .extend(crate::preview::road_style(road.lanes(), road.speed_limit));
        let points = road.centre.points();
        self.lines.push(points.len() as f32);
        self.lines
            .extend(points.iter().flat_map(|&p| (p + offset).to_array()));
        self.line_kinds
            .extend([road.lanes().width(), road.backward.is_empty() as u8 as f32]);
    }

    fn plot(&mut self, site: &Site) {
        self.buildings.extend([
            site.pos.x,
            site.pos.y,
            angle(site.facing),
            site.size.x,
            site.size.y,
            if self.buildable { 0. } else { 1. },
        ]);
        self.paste_buildings.extend([
            site.pos.x,
            site.pos.y,
            angle(site.facing),
            site.model.index() as f32,
            site.size.x,
            site.size.y,
        ]);
    }
}

#[wasm_bindgen]
impl Sim {
    /// Counts include unchecked items so the player can see what switching
    /// a filter back on would add. Only checked items are highlighted.
    pub fn area_preview(
        &mut self,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        roads: bool,
        buildings: bool,
    ) -> Vec<u32> {
        let graph = self.world.graph();
        let selection = Selection::within(graph, &self.town, Vec2::new(ax, ay), Vec2::new(bx, by));
        let mut shown = Shown {
            buildable: true,
            ..Shown::default()
        };
        let counts = vec![
            selection.roads.len() as u32,
            selection.buildings.len() as u32,
        ];
        if roads {
            for &id in &selection.roads {
                let road = graph.segment(id);
                shown.street(road, Vec2::ZERO);
                shown
                    .heights
                    .extend([road.from, road.to].map(|node| f32::from(graph.node(node).level)));
            }
            // The whole cut is one edit. Round the refund only once.
            let cut = Edit {
                removed_segments: selection.roads,
                ..Edit::default()
            };
            shown.cost = self.world.budget().price(sim::budget::cost(graph, &cut));
        }
        if buildings {
            for (id, site) in &selection.buildings {
                shown
                    .plot_designs
                    .push(self.designs.design(*id, site.model, site.pos));
                shown.plot(site);
            }
        }
        self.show(shown);
        counts
    }

    #[allow(clippy::too_many_arguments)]
    pub fn copy_area(
        &mut self,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        roads: bool,
        buildings: bool,
        cut: bool,
    ) -> bool {
        let mut selection = Selection::within(
            self.world.graph(),
            &self.town,
            Vec2::new(ax, ay),
            Vec2::new(bx, by),
        );
        if !roads {
            selection.roads.clear();
        }
        if !buildings {
            selection.buildings.clear();
        }
        let Some(copy) = selection.copy(&self.world) else {
            return false;
        };
        self.designs.copied = selection
            .buildings
            .iter()
            .map(|(id, site)| self.designs.design(*id, site.model, site.pos))
            .collect();
        self.clipboard = Some(copy);
        if cut {
            for (id, _) in selection.buildings {
                self.town.remove(self.world.graph(), id, self.world.tick());
            }
            if selection.roads.is_empty() {
                return self.build_end();
            }
            // changing_roads closes the building stroke, including any
            // neighbours that needed a new driveway after the cut.
            self.changing_roads(false, |sim| {
                sim.world.edit(|graph| {
                    let mut edit = Edit::default();
                    for id in selection.roads {
                        edit.then(editor::remove_piece(graph, id));
                    }
                    (edit, ())
                })
            });
        }
        true
    }

    /// The selected or proposed buildings, in the same layout as buildings().
    pub fn paste_buildings(&self) -> Vec<f32> {
        self.shown.paste_buildings.clone()
    }

    pub fn paste_preview(&mut self, x: f32, y: f32) {
        self.plan_paste(Vec2::new(x, y));
    }

    pub fn paste_area(&mut self, x: f32, y: f32) -> bool {
        let Some(plan) = self.plan_paste(Vec2::new(x, y)) else {
            return false;
        };
        if !self.shown.buildable {
            return false;
        }
        let sites = plan.sites.clone();
        let built = self.building(|sim| plan.build(&mut sim.world, &mut sim.town));
        if built {
            for (i, site) in sites.iter().enumerate() {
                if let Some(id) = self.town.building_at(site.pos) {
                    self.designs
                        .remember(id, site.model, site.pos, self.designs.copied[i]);
                }
            }
        }
        // A buildings-only paste has no road edit to close its stroke.
        self.build_end();
        built
    }
}

impl Sim {
    pub fn has_clipboard(&self) -> bool {
        self.clipboard.is_some()
    }

    fn plan_paste(&mut self, at: Vec2) -> Option<Paste> {
        let copy = self.clipboard.as_ref()?;
        let plan = copy.plan(self.world.graph(), &self.town, at);
        let mut shown = Shown {
            buildable: plan.problem.is_none(),
            note: plan
                .problem
                .clone()
                .unwrap_or_else(|| "Click to paste".into()),
            ..Shown::default()
        };
        for (road, offset) in copy.roads(at) {
            shown.street(road, offset);
            shown.heights.extend(copy.levels(road).map(f32::from));
            shown
                .line_sidewalks
                .push(crate::sidewalks::town_street(road.lanes(), road.speed_limit) as u8);
        }
        shown.plot_designs.clone_from(&self.designs.copied);
        for site in &plan.sites {
            shown.plot(site);
        }
        self.show(shown);
        if self.shown.buildable {
            self.price(plan.cost());
        }
        Some(plan)
    }
}

impl Sim {
    /// Seeds in preview order, including a selection before the player copies it.
    pub fn plot_designs(&self) -> &[i32] {
        &self.shown.plot_designs
    }
}
