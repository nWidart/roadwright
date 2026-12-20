//! Preview and build a grid or a parallel road as one change.

use super::preview::{show_layout_with_lanes, show_roundabout_slips};
use super::{Laid, Shown, Sim, footprints, options};
use glam::Vec2;
use sim::curve::Bezier;
use sim::editor;
use sim::graph::{Edit, Graph, Lanes};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    /// Works out the grid of blocks about `block` metres across dragged from
    /// `x0`, `y0` to the pointer, for the `preview_*` calls to report.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_preview(
        &mut self,
        x0: f32,
        y0: f32,
        x: f32,
        y: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) {
        let options = options(reach, assist, false, self.road_lanes);
        let (from, to) = (Vec2::new(x0, y0), Vec2::new(x, y));
        let grid = editor::grid(self.world.graph(), from, to, block, options);
        let (across, down) = grid.blocks;
        let size = match grid.size {
            (along, wide) if (along - wide).abs() < 0.5 => format!("{along:.0} m"),
            (along, wide) => format!("{along:.0} × {wide:.0} m"),
        };
        let about = format!("{across} × {down} blocks of {size}");
        self.show_pieces(grid.pieces, &about, speed_limit);
    }

    /// Builds the grid that `grid_preview` shows, as one change. Returns
    /// whether it was built.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_build(
        &mut self,
        x0: f32,
        y0: f32,
        x: f32,
        y: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) -> bool {
        let options = options(reach, assist, false, self.road_lanes);
        let (from, to) = (Vec2::new(x0, y0), Vec2::new(x, y));
        let grid = editor::grid(self.world.graph(), from, to, block, options);
        let built = self.build_pieces(&grid.pieces, speed_limit);
        if !built {
            self.grid_preview(x0, y0, x, y, block, reach, assist, speed_limit);
        }
        built
    }

    /// Previews a 3-click grid from baseline `(x0, y0) -> (x1, y1)` expanded
    /// toward `(x2, y2)` with block spacing `block`. With a one-way road
    /// chosen, the streets inside are one-way and the roads round the edge
    /// two-way.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_axis_preview(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) {
        let options = options(reach, assist, false, self.road_lanes);
        let grid = editor::grid_from_axis(
            self.world.graph(),
            Vec2::new(x0, y0),
            Vec2::new(x1, y1),
            Vec2::new(x2, y2),
            block,
            options,
        );
        let (across, _) = grid.blocks;
        let about = format!(
            "{across} block{} · {:.0} m",
            if across == 1 { "" } else { "s" },
            grid.size.1
        );
        self.show_pieces_with_lanes(grid.pieces, grid.piece_lanes, &about, speed_limit);
    }

    /// Builds the 3-click grid previewed by `grid_axis_preview`.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_axis_build(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) -> bool {
        let options = options(reach, assist, false, self.road_lanes);
        let grid = editor::grid_from_axis(
            self.world.graph(),
            Vec2::new(x0, y0),
            Vec2::new(x1, y1),
            Vec2::new(x2, y2),
            block,
            options,
        );
        let styled: Vec<(Bezier, Lanes)> = grid.pieces.into_iter().zip(grid.piece_lanes).collect();
        let built = self.build_pieces_with_lanes(&styled, speed_limit);
        if !built {
            self.grid_axis_preview(x0, y0, x1, y1, x2, y2, block, reach, assist, speed_limit);
        }
        built
    }

    /// Works out the road `spacing` metres from the road nearest the
    /// pointer, on the side the pointer is on.
    pub fn parallel_preview(&mut self, x: f32, y: f32, spacing: f32, speed_limit: f32) {
        match editor::parallel(self.world.graph(), Vec2::new(x, y), spacing) {
            Some(parallel) => {
                let about = format!("{spacing:.0} m apart");
                self.show_pieces(parallel.pieces, &about, speed_limit)
            }
            None => {
                let prompt = self
                    .world
                    .graph()
                    .nearest_segment(Vec2::new(x, y), 1.5 * spacing)
                    .is_none();
                self.show(Shown {
                    prompt,
                    note: if prompt {
                        "Point beside a road."
                    } else {
                        "Parallel needs a ground road."
                    }
                    .into(),
                    ..Shown::default()
                })
            }
        }
    }

    /// Builds the road that `parallel_preview` shows. Returns whether it was
    /// built.
    pub fn parallel_build(&mut self, x: f32, y: f32, spacing: f32, speed_limit: f32) -> bool {
        let built = match editor::parallel(self.world.graph(), Vec2::new(x, y), spacing) {
            Some(parallel) => self.build_pieces(&parallel.pieces, speed_limit),
            None => false,
        };
        if !built {
            self.parallel_preview(x, y, spacing, speed_limit);
        }
        built
    }

    /// Shows the roads that `pieces` would make. Works them out again only
    /// when the pieces, the roads, the buildings, the kind of road or the
    /// budget have changed: a grid or a parallel road stays the same over
    /// many moves of the pointer.
    pub(super) fn show_pieces(&mut self, pieces: Vec<Bezier>, about: &str, speed_limit: f32) {
        let piece_lanes = vec![self.road_lanes; pieces.len()];
        self.show_pieces_with_lanes(pieces, piece_lanes, about, speed_limit);
    }

    fn show_pieces_with_lanes(
        &mut self,
        pieces: Vec<Bezier>,
        piece_lanes: Vec<Lanes>,
        about: &str,
        speed_limit: f32,
    ) {
        let laid = Laid {
            pieces,
            piece_lanes,
            roads: self.world.road_changes(),
            buildings: self.town.building_changes(),
            speed_limit,
            budget: *self.world.budget(),
        };
        if self.laid.as_ref() == Some(&laid) {
            return;
        }
        let styled: Vec<(Bezier, Lanes)> = laid
            .pieces
            .iter()
            .copied()
            .zip(laid.piece_lanes.iter().copied())
            .collect();
        let graph = self.world.graph();
        let mut trial = graph.clone();
        let (edit, layout) = editor::lay_with_lanes(&mut trial, &styled, speed_limit);
        self.shown = show_layout_with_lanes(graph, &layout, about, &laid.piece_lanes, speed_limit);
        if self.shown.buildable {
            self.show_trial(&trial, &edit);
        }
        self.laid = Some(laid);
    }

    /// Adds to what is shown the buildings that the roads `build` builds
    /// would move back or pull down, as the preview of an upgrade shows
    /// them, and says how many in the note. Adds what the roads cost too.
    pub(super) fn show_room(&mut self, build: impl FnOnce(&mut Graph, &mut Shown) -> Edit) {
        let mut trial = self.world.graph().clone();
        let edit = build(&mut trial, &mut self.shown);
        self.show_trial(&trial, &edit);
    }

    pub(super) fn show_trial(&mut self, trial: &Graph, edit: &Edit) {
        let room = self.town.make_room(trial, edit);
        self.shown.buildings = footprints(&self.town, &room);
        if !room.removed.is_empty() {
            self.protect_buildings();
            if !room.noisy.is_empty() {
                self.shown.note += &format!(
                    " · {} made noisy",
                    sim::town::count(room.noisy.len(), "home")
                );
            }
            return;
        }
        for said in room.said() {
            self.shown.note += &format!(" · {said}");
        }
        if self.road_lanes.bus.contains(&true) {
            // Splitting a street keeps its paint. Highlight only new lanes.
            let kept: Vec<_> = edit
                .removed_segments
                .iter()
                .flat_map(|&id| trial.segment(id).ways())
                .filter(|&lane| trial.bus_only(lane))
                .flat_map(|lane| trial.lanes_in_place_of(lane))
                .collect();
            for &id in &edit.added_segments {
                for lane in trial
                    .segment(id)
                    .ways()
                    .filter(|&lane| trial.bus_only(lane) && !kept.contains(&lane))
                {
                    self.shown.bus_lane(trial, lane);
                }
            }
            if !self.shown.bus_lanes.is_empty() {
                self.shown.note += if self.road_lanes.bus[1] {
                    " · Bus lanes both ways"
                } else {
                    " · Bus lane"
                };
            }
        }
        self.price(sim::budget::cost(trial, edit));
    }

    pub(super) fn protect_buildings(&mut self) {
        self.shown.buildable = false;
        self.shown.note =
            "Buildings in the way. Move them with Look or choose another route.".into();
    }

    fn build_pieces(&mut self, pieces: &[Bezier], speed_limit: f32) -> bool {
        let lanes = self.road_lanes;
        let styled: Vec<(Bezier, Lanes)> = pieces.iter().map(|&p| (p, lanes)).collect();
        self.build_pieces_with_lanes(&styled, speed_limit)
    }

    fn build_pieces_with_lanes(&mut self, pieces: &[(Bezier, Lanes)], speed_limit: f32) -> bool {
        let (curves, lanes) = pieces.iter().copied().unzip();
        self.show_pieces_with_lanes(curves, lanes, "", speed_limit);
        if !self.shown.buildable {
            return false;
        }
        self.building(|sim| {
            let edit = sim.world.try_edit(|graph| {
                let edit = editor::build_layout_with_lanes(graph, pieces, speed_limit);
                (edit.clone(), edit)
            });
            // Not built if the budget does not cover it.
            edit.is_some_and(|edit| !edit.is_empty())
        })
    }
}

#[wasm_bindgen]
impl Sim {
    /// True inside a four-way roundabout, including when a corner is blocked.
    pub fn roundabout_slips_preview(&mut self, x: f32, y: f32, speed: f32) -> bool {
        self.roundabout_slips(Vec2::new(x, y), speed, false)
    }

    /// Build the missing turns as a single undo step.
    pub fn roundabout_slips_build(&mut self, x: f32, y: f32, speed: f32) -> bool {
        self.roundabout_slips(Vec2::new(x, y), speed, true)
    }
}

impl Sim {
    fn roundabout_slips(&mut self, point: Vec2, speed: f32, build: bool) -> bool {
        if self.road_lanes != Lanes::one_way(1)
            || self.road_level != 0
            || self.road_drawing()
            || self.road_flipped
            || self.road_held
        {
            return false;
        }
        self.plan_slips(point, speed, build)
    }
}

#[wasm_bindgen]
impl Sim {
    /// The junction panel already has a ring. It needs no drawing gesture.
    pub fn junction_slips(&mut self, node: u32, speed: f32, build: bool) -> bool {
        self.ring_centre(node)
            .is_some_and(|(x, y)| self.plan_slips(Vec2::new(x, y), speed, build))
    }
}

impl Sim {
    fn plan_slips(&mut self, point: Vec2, speed: f32, build: bool) -> bool {
        let Some(planned) =
            sim::roundabout::slip_roads(self.world.graph(), point, speed, self.slip_lane)
        else {
            return false;
        };
        let slips = match planned {
            Ok(slips) => slips,
            Err(note) => {
                self.show(Shown {
                    note,
                    ..Shown::default()
                });
                return !build;
            }
        };
        self.show(show_roundabout_slips(&slips));
        self.show_trial(&slips.graph, &slips.edit);
        if !build {
            return true;
        }
        self.shown.buildable
            && self.building(|sim| {
                sim.world
                    .try_edit(|graph| {
                        *graph = slips.graph;
                        (slips.edit, ())
                    })
                    .is_some()
            })
    }
}
