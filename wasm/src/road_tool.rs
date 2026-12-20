//! Draw a road one click at a time and choose its shape and lanes.

mod ramps;

use super::preview::{mark, show, show_layout_with_lanes, show_start, slip_path};
use super::{Shown, Sim};
use glam::Vec2;
use sim::editor;
use sim::editor::Preview;
use sim::graph::Lanes;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    pub fn street_corner(&mut self, x: f32, y: f32) {
        self.tool.set_corner(Vec2::new(x, y));
    }

    pub fn clear_street_corner(&mut self) {
        self.tool.clear_corner();
    }

    /// A tap can continue a street, but must never swing back behind the
    /// pin. Drags and held radii still have the full range of turns.
    pub fn straight_tap(&self, x: f32, y: f32, reach: f32, assist: bool, speed: f32) -> bool {
        if self.highway_pair || self.road_held {
            return false;
        }
        let graph = self.world.graph();
        let options = self.road_options(reach, assist, false);
        let pointer = Vec2::new(x, y);
        let Some((from, heading)) = self.tool.active_start(graph, pointer, options) else {
            return true;
        };
        // Beyond 60 degrees a circular continuation turns over 120 degrees.
        // Leave square corners and backwards taps on the straight grid.
        if heading.dot((pointer - from).normalize_or_zero()) < 0.5 {
            return true;
        }
        if self.road_curve_mode == 0 {
            return false;
        }
        // Snapping can change either tangent. Check the actual curve too.
        let Preview::Road(plan) = self.tool.preview_at_speed(graph, pointer, options, speed) else {
            return true;
        };
        let chord = (plan.curve.end() - plan.curve.start()).normalize_or_zero();
        plan.curve.direction(0.).dot(chord) < 0.5 || plan.curve.direction(1.).dot(chord) < 0.5
    }

    /// The fixed end of the next piece, including its deck height.
    pub fn continuation_pin(&self) -> Vec<f32> {
        match (self.tool.pin(), self.tool.start_level()) {
            (Some(pin), Some(level)) if self.tool.carries_on() => vec![pin.x, pin.y, level.into()],
            _ => Vec::new(),
        }
    }

    pub fn street_pin(&self) -> Vec<f32> {
        self.tool
            .pin()
            .map_or_else(Vec::new, |p| p.to_array().to_vec())
    }

    /// Distance between overlapping straight runs on the current map.
    pub fn parallel_gap(&self) -> Option<u32> {
        let &[x, y, u, v] = self.shown.line.as_slice() else {
            return None;
        };
        let start = Vec2::new(x, y);
        let span = Vec2::new(u, v) - start;
        let direction = span.try_normalize()?;
        let graph = self.world.graph();
        graph
            .live_segments()
            .filter_map(|id| {
                let surface = graph.segment(id).surface();
                let &[a, b] = surface.points() else {
                    return None;
                };
                let gap = direction.perp_dot(a - start).abs();
                let left = direction.dot(a - start);
                let right = direction.dot(b - start);
                ((1.0..=100.0).contains(&gap)
                    && direction.perp_dot(b - a).abs() < 0.1
                    && left.max(right) > 0.
                    && left.min(right) < span.length())
                .then(|| gap.round() as u32)
            })
            .min()
    }

    /// Draw both carriageways from the median, or just one from its centre.
    pub fn set_highway_pair(&mut self, paired: bool) {
        let paired = paired && self.road_lanes.backward == 0 && self.road_lanes.forward >= 2;
        if self.highway_pair != paired {
            self.road_stop();
            self.highway_pair = paired;
        }
    }

    /// Sets the road curve mode: 0 = short turn (tight rounded corner +
    /// straight leg), 1 = wide curve (sweeping circular arc).
    pub fn set_road_curve_mode(&mut self, mode: u8) {
        self.road_curve_mode = mode.min(1);
    }

    pub fn road_curve_mode(&self) -> u8 {
        self.road_curve_mode
    }

    /// Works out what the road tool would do with the pointer at `x`, `y`,
    /// for the `preview_*` calls to report. `reach` is how close in metres
    /// the pointer must be to a junction or road to attach to it.
    pub fn road_preview(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
        assist: bool,
        straight: bool,
        speed_limit: f32,
    ) {
        let options = self.road_options(reach, assist, straight);
        let pointer = Vec2::new(x, y);
        if self.highway_pair {
            let graph = self.world.graph();
            if !self.tool.is_drawing() {
                let end = editor::HighwayEnd::at(graph, pointer, options);
                let mut shown = Shown {
                    buildable: true,
                    ..Shown::default()
                };
                if let Some(dir) = end.heading {
                    for side in [-1., 1.] {
                        shown.marks.extend(mark(
                            end.point + dir.perp() * side * sim::interchange::OFFSET,
                            super::MARK_JUNCTION,
                        ));
                    }
                    shown.note = "Extend both carriageways".into();
                } else {
                    shown.marks.extend(mark(end.point, super::MARK_OPEN_GROUND));
                    shown.note = "Start in the middle of the highway".into();
                }
                self.show(shown);
                return;
            }
            let mut trial = graph.clone();
            let (edit, plan) = self.tool.lay_highway(
                &mut trial,
                pointer,
                options,
                self.road_curve_mode == 0,
                speed_limit,
            );
            let lanes = options.lanes;
            let about = format!("{}+{} lanes", lanes.forward, lanes.forward);
            let mut shown = show_layout_with_lanes(
                graph,
                &plan.layout,
                &about,
                &vec![lanes; plan.layout.plans.len()],
                speed_limit,
            );
            shown.bend = plan.radius;
            self.show(shown);
            if self.shown.buildable {
                self.show_trial(&trial, &edit);
            }
            return;
        }
        // Short-turn curve mode: when extending on the ground from a known
        // road heading, build a compact rounded turn + straight leg.
        if let Some(turn) = self.short_turn(pointer, options, speed_limit) {
            let about = if turn.angle_deg > 1.0 {
                format!("{:.0} m · {:.0}°", turn.length, turn.angle_deg)
            } else {
                format!("{:.0} m", turn.length)
            };
            self.show_pieces(turn.pieces, &about, speed_limit);
            return;
        }
        let graph = self.world.graph();
        match self
            .tool
            .preview_at_speed(graph, pointer, options, speed_limit)
        {
            Preview::Start(anchor, guides) => {
                self.show(show_start(graph, anchor, pointer, options, &guides))
            }
            Preview::Road(plan) => {
                let mut shown = show(graph, &plan, self.road_lanes);
                shown
                    .styles
                    .extend(super::preview::road_style(self.road_lanes, speed_limit));
                let slip = ramps::is_slip(options.lanes, speed_limit);
                if slip && let Some(problem) = ramps::target_problem(graph, &plan, options) {
                    shown.note = problem;
                    shown.buildable = false;
                }
                self.show(shown);
                if self.shown.buildable {
                    let lanes = self.road_lanes;
                    self.show_room(|trial, shown| {
                        let (edit, built) = editor::build_with(trial, &plan, speed_limit, lanes);
                        let roads = &edit.added_segments[built.pieces..];
                        if slip {
                            ramps::check_turns(trial, &plan, roads, options.flipped, shown);
                        }
                        if lanes == Lanes::one_way(1)
                            && plan.levels == [0, 0]
                            && !plan.slips.is_empty()
                        {
                            shown.slip_path = slip_path(trial, &plan, roads);
                        }
                        edit
                    });
                }
            }
        }
    }

    /// Starts a road at the pointer, or builds the piece to it. Returns whether a piece was built. If it
    /// tried to build one and could not, the preview is the one for this
    /// click, so that its note says why: a finger taps with no preview
    /// first. The other calls that build roads do the same.
    pub fn road_click(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
        assist: bool,
        straight: bool,
        speed_limit: f32,
    ) -> bool {
        let options = self.road_options(reach, assist, straight);
        let was_drawing = self.tool.is_drawing();
        // A tap may have no prior preview. Check this exact edit before
        // changing the graph, traffic, budget or undo history.
        if was_drawing {
            self.road_preview(x, y, reach, assist, straight, speed_limit);
            if !self.shown.buildable {
                return false;
            }
        }
        let pointer = Vec2::new(x, y);
        if self.highway_pair {
            let graph = self.world.graph();
            if !was_drawing {
                self.tool.start_highway(
                    editor::HighwayEnd::at(graph, pointer, options),
                    options.level,
                );
                return false;
            }
            let built = self.changing_roads(self.tool.carries_on(), |sim| {
                sim.world.try_edit(|g| {
                    sim.tool
                        .lay_highway(g, pointer, options, sim.road_curve_mode == 0, speed_limit)
                })
            });
            let Some(plan) = built.filter(|plan| plan.layout.problem().is_none()) else {
                self.road_preview(x, y, reach, assist, straight, speed_limit);
                return false;
            };
            if let Some(next) = plan.next {
                self.tool.start_highway(next, options.level);
            } else {
                self.tool.stop();
            }
            return true;
        }
        if let Some(turn) = self.short_turn(pointer, options, speed_limit) {
            let lanes = self.road_lanes;
            let built = self.changing_roads(self.tool.carries_on(), |sim| {
                let edit = sim.world.try_edit(|graph| {
                    let edit = editor::build_layout(graph, &turn.pieces, speed_limit, lanes);
                    (edit.clone(), edit)
                });
                edit.is_some_and(|e| !e.is_empty())
            });
            if built {
                if turn.end_anchor.is_free() {
                    self.tool.continue_from(
                        self.world.graph(),
                        turn.end_point,
                        turn.end_heading,
                        0,
                    );
                } else {
                    self.tool.stop();
                }
                self.end_flip();
                return true;
            }
            self.road_preview(x, y, reach, assist, straight, speed_limit);
            return false;
        }
        let built = self.changing_roads(self.tool.carries_on(), |sim| {
            sim.tool
                .click(&mut sim.world, Vec2::new(x, y), options, speed_limit)
        });
        // A road started on a raised end carries on at its level. A click
        // that built nothing leaves the level chosen for the next point.
        if (built || !was_drawing)
            && let Some(level) = self.tool.start_level()
        {
            self.road_level = level;
        }
        if was_drawing && !built {
            self.road_preview(x, y, reach, assist, straight, speed_limit);
        }
        self.end_flip();
        built
    }

    /// Whether a road has been started and not yet finished.
    pub fn road_drawing(&self) -> bool {
        self.tool.is_drawing()
    }

    /// Stops drawing the road. What was built of it stays.
    pub fn road_stop(&mut self) {
        self.tool.stop();
        self.end_flip();
        self.show(Shown::default());
    }

    /// The flip ends with the road: call after anything that may leave the
    /// road tool not drawing. The next road is drawn from its start.
    pub(super) fn end_flip(&mut self) {
        if !self.tool.is_drawing() {
            self.road_flipped = false;
        }
    }

    /// Sets whether the road tool draws a one-way road from its end: its
    /// traffic then runs from the pointer to where the road was started.
    /// It does nothing for a two-way road. Goes off when the road is
    /// finished or stopped. Changes nothing once a piece of the road being
    /// drawn is built, so that a road never turns round half way.
    pub fn set_road_flipped(&mut self, flipped: bool) {
        if self.road_can_flip() {
            self.road_flipped = flipped;
        }
    }

    /// Whether `set_road_flipped` would change anything now.
    pub fn road_can_flip(&self) -> bool {
        !self.tool.carries_on()
    }

    /// Whether the road tool draws a one-way road from its end.
    pub fn road_flipped(&self) -> bool {
        self.road_flipped
    }

    /// Sets how many lanes the roads that the road tool builds have each
    /// way. Zero `backward` makes them one-way.
    /// Roads the town has not yet unlocked are built as streets instead.
    pub fn set_road_lanes(&mut self, forward: u8, backward: u8) {
        let lanes = Lanes {
            forward,
            backward,
            added: 0,
            bus: [false; 2],
        };
        self.road_lanes = if self.lanes_unlocked(lanes) {
            lanes
        } else {
            Lanes::default()
        };
    }

    /// Zero for ordinary roads, one for the drawing direction, two for both.
    pub fn set_road_bus_lanes(&mut self, sides: u8) {
        let lanes = &mut self.road_lanes;
        lanes.bus = [
            sides > 0 && lanes.forward >= 2,
            sides == 2 && lanes.backward >= 2,
        ];
    }

    /// Sets whether a slip road that the road tool builds gets a lane
    /// beside it, on the road it leaves or joins. Without one it leaves
    /// straight from the kerb lane, or joins straight into it.
    pub fn set_slip_lane(&mut self, on: bool) {
        self.slip_lane = on;
    }

    /// Sets whether the road tool holds a radius. While it does, a road
    /// that has a direction to leave in is the arc of that radius, and the
    /// pointer picks only the side and how far round. Turned on while the
    /// preview is a road that bends, it holds the radius of that road. At
    /// any other time it holds the radius held last, or 30 m the first
    /// time. It stays on from one road to the next until it is turned off.
    /// `previewing` is whether the player has the preview in front of
    /// them: the last one worked out is left over once the pointer is off
    /// the map.
    pub fn set_road_hold(&mut self, on: bool, previewing: bool) {
        if on
            && previewing
            && !self.road_held
            && let Some(radius) = self.shown.bend
        {
            self.road_hold = radius.clamp(editor::MIN_RADIUS, editor::MOST_HOLD);
        }
        self.road_held = on;
    }

    /// The radius that the road tool holds, m, or 0 while it holds none.
    pub fn road_hold(&self) -> f32 {
        if self.road_held { self.road_hold } else { 0.0 }
    }

    /// Makes the radius held one step larger if `up`, else one step
    /// smaller (see `editor::hold_step`). Does nothing while none is held.
    pub fn step_road_hold(&mut self, up: bool) {
        if self.road_held {
            self.road_hold = editor::hold_step(self.road_hold, up);
        }
    }
}

impl Sim {
    // A compact turn has no place for a held arc or a slip lane. Let the
    // ordinary planner handle those, including a loop joining two roads.
    fn short_turn(
        &self,
        pointer: Vec2,
        options: editor::Options,
        speed: f32,
    ) -> Option<editor::ShortTurn> {
        if self.road_curve_mode != 0
            || self.road_held
            || options.straight
            || self.road_level != 0
            || self.tool.start_level() != Some(0)
            || self.road_flipped
        {
            return None;
        }
        let graph = self.world.graph();
        let (from, heading) = self.tool.active_start(graph, pointer, options)?;
        if self.road_lanes.backward == 0
            && let Preview::Road(plan) = self.tool.preview_at_speed(graph, pointer, options, speed)
            && (!plan.slips.is_empty()
                || (ramps::is_slip(options.lanes, speed)
                    && ramps::target_problem(graph, &plan, options).is_some()))
        {
            return None;
        }
        editor::short_turn(graph, from, heading, pointer, options)
    }
}
