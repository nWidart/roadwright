//! Turn a road plan into the lines, marks and labels the player sees.

use super::surfaces::lay_bridges;
use super::{
    MARK_CROSSING, MARK_JUNCTION, MARK_ON_ROAD, MARK_OPEN_GROUND, MARK_PASS, MARK_PROBLEM, Shown,
    Sim,
};
use glam::Vec2;
use sim::editor;
use sim::editor::{Anchor, Layout, Options, Plan, Problem};
use sim::graph::{Graph, LANE_WIDTH, Lanes, SegmentId};
use wasm_bindgen::prelude::wasm_bindgen;

/// Keep the width and direction format used by native clients separate.
pub(super) fn road_style(lanes: Lanes, speed: f32) -> [f32; 4] {
    [
        speed,
        lanes.shift(),
        lanes.backward.into(),
        f32::from(lanes.kind() == Lanes::one_way(1)),
    ]
}

/// A level 1 road can pass above and below other roads in one stroke.
fn pass_label(plans: &[Plan]) -> &'static str {
    let (mut over, mut under) = (false, false);
    for plan in plans {
        for pass in &plan.passes {
            let height = plan.height_at(plan.line.param_at(pass.along));
            if height > f32::from(pass.level) {
                over = true;
            } else {
                under = true;
            }
        }
    }
    match (over, under) {
        (true, true) => "Overpass · Underpass",
        (true, false) => "Overpass",
        (false, true) => "Underpass",
        (false, false) => "",
    }
}

#[wasm_bindgen]
impl Sim {
    pub fn preview_pass_label(&self) -> String {
        self.shown.pass_label.into()
    }

    /// Speed, surface offset, backward lanes and unused shoulder per road.
    pub fn preview_road_styles(&self) -> Vec<f32> {
        self.shown.styles.clone()
    }

    /// The middle of the planned road as x, y pairs. Empty when not drawing.
    pub fn preview_line(&self) -> Vec<f32> {
        self.shown.line.clone()
    }

    /// x, y, kind for each mark: 0 an end in open ground, 1 an end on a
    /// junction, 2 an end on a road, 3 a crossing, 4 the place of a problem,
    /// 5 where the road goes over or under another.
    pub fn preview_marks(&self) -> Vec<f32> {
        self.shown.marks.clone()
    }

    /// The path cars take through a one-lane slip road on the ground,
    /// as x, y pairs. Empty when the full road and its links should show.
    pub fn preview_slip_path(&self) -> Vec<f32> {
        self.shown.slip_path.clone()
    }

    /// For each slip road end: point count, index of the end in
    /// `preview_marks`, unit direction x, y across the lane from the kerb,
    /// then x, y along the middle of the added lane. Without an added lane
    /// the bar points into the road. Before the first click only a bar shows.
    pub fn preview_slips(&self) -> Vec<f32> {
        self.shown.slips.clone()
    }

    /// Speed of the road beside each strip in `preview_slips`, for its paint.
    pub fn preview_slip_speeds(&self) -> Vec<f32> {
        self.shown.slip_speeds.clone()
    }

    /// x1, y1, x2, y2 of the line the road was straightened onto, or empty.
    pub fn preview_guide(&self) -> Vec<f32> {
        self.shown.guide.clone()
    }

    /// The stretches of the planned road over water, laid out as `bridges`.
    pub fn preview_bridges(&self) -> Vec<f32> {
        self.shown.bridges.clone()
    }

    /// Length and angles of the planned road, or why it cannot be built.
    pub fn preview_note(&self) -> String {
        self.shown.note.clone()
    }

    /// Instructions for empty ground are not a refused edit.
    pub fn preview_prompt(&self) -> bool {
        self.shown.prompt
    }

    pub fn preview_too_short(&self) -> bool {
        self.shown.too_short
    }

    pub fn preview_buildable(&self) -> bool {
        self.shown.buildable
    }

    /// x1, y1, x2, y2 of each guide line that the end of the planned road
    /// sticks to, from the junction it carries on from.
    pub fn preview_guides(&self) -> Vec<f32> {
        self.shown.guides.clone()
    }

    /// Where the planned road splits from or joins a one-way road, the way
    /// from each lane in to each lane out there: for each, the number of
    /// points, 1 if it leads from or to the new road else 0, then x, y for
    /// each point.
    pub fn preview_links(&self) -> Vec<f32> {
        self.shown.links.clone()
    }

    /// The roads of the grid or parallel road previewed: for each, the
    /// number of points, then x, y for each point.
    pub fn preview_lines(&self) -> Vec<f32> {
        self.shown.lines.clone()
    }

    /// How wide each road of `preview_lines` is and whether it is one-way,
    /// laid out as `Shown::line_kinds`.
    pub fn preview_line_kinds(&self) -> Vec<f32> {
        self.shown.line_kinds.clone()
    }

    /// Whether to draw a sidewalk for each road in a mixed layout.
    pub fn preview_sidewalks(&self) -> Vec<u8> {
        self.shown.line_sidewalks.clone()
    }

    /// The buildings that the roads previewed move or pull down, laid out
    /// as `Shown::buildings`.
    pub fn preview_buildings(&self) -> Vec<f32> {
        self.shown.buildings.clone()
    }

    pub(super) fn show(&mut self, shown: Shown) {
        self.shown = shown;
        self.laid = None;
    }
}

pub(super) fn mark(point: Vec2, kind: f32) -> [f32; 3] {
    [point.x, point.y, kind]
}

/// A line between two points, as x1, y1, x2, y2.
fn line_between(from: Vec2, to: Vec2) -> [f32; 4] {
    [from.x, from.y, to.x, to.y]
}

/// Lines between pairs of points, each laid out as `line_between`.
fn lines_between(ends: &[(Vec2, Vec2)]) -> Vec<f32> {
    ends.iter()
        .flat_map(|&(from, to)| line_between(from, to))
        .collect()
}

fn anchor_mark(anchor: Anchor) -> f32 {
    match anchor {
        Anchor::Free(_) => MARK_OPEN_GROUND,
        Anchor::Node(_) => MARK_JUNCTION,
        Anchor::Road { .. } => MARK_ON_ROAD,
    }
}

/// A one-way road can start by the kerb. Show the bar there even
/// before the first click, while the player is still choosing a side.
pub(super) fn show_start(
    graph: &Graph,
    anchor: Anchor,
    pointer: Vec2,
    options: Options,
    guides: &[(Vec2, Vec2)],
) -> Shown {
    let mut point = anchor.point(graph);
    let mut slips = Vec::new();
    let side = match anchor {
        Anchor::Road { segment, along } => Some((segment, along)),
        Anchor::Node(node) if options.lanes.backward == 0 => {
            editor::Slip::opposite(graph, node).map(|slip| (slip.segment, slip.along))
        }
        _ => None,
    };
    if let Some((segment, along)) = side
        && options.lanes.backward == 0
    {
        let road = graph.segment(segment);
        let toward = if anchor.on_divided_highway(graph) {
            point + road.centre.direction_at(along).perp()
        } else {
            pointer
        };
        point = editor::kerb_toward(graph, segment, along, toward);
        let centre = graph.segment(segment).centre.point_at(along);
        let out = (point - centre).normalize();
        let across = if options.slip_lane { out } else { -out };
        slips.extend([0.0, 0.0, across.x, across.y]);
    }
    Shown {
        start_level: Some(editor::anchor_level(graph, anchor, options.level)),
        marks: mark(point, anchor_mark(anchor)).to_vec(),
        guides: lines_between(guides),
        slips,
        buildable: true,
        ..Shown::default()
    }
}

/// Follow the turns at the ends, then the lane between them. The trial
/// build already knows exactly where each turn meets the lane.
pub(super) fn slip_path(graph: &Graph, plan: &Plan, roads: &[SegmentId]) -> Vec<f32> {
    // At a fork with several choices keep the separate lane links visible.
    if plan.links.len() != plan.slips.len() {
        return Vec::new();
    }
    let mut start = None;
    let mut end = None;
    for (slip, (turn, _)) in plan.slips.iter().zip(&plan.links) {
        if slip.leaving {
            start = Some(turn.as_slice());
        } else {
            end = Some(turn.as_slice());
        }
    }
    lane_path(graph, roads, start, end)
}

fn lane_path(
    graph: &Graph,
    roads: &[SegmentId],
    start: Option<&[Vec2]>,
    end: Option<&[Vec2]>,
) -> Vec<f32> {
    let mut path = Vec::new();
    if let Some(points) = start {
        path.extend_from_slice(points);
    }
    for (i, &road) in roads.iter().enumerate() {
        let lane = graph.edge(graph.segment(road).forward[0]);
        let from = if i == 0 && start.is_some() {
            lane.lane_start()
        } else {
            0.0
        };
        let to = if i + 1 == roads.len() && end.is_some() {
            lane.lane_end()
        } else {
            lane.length
        };
        path.extend(lane.path.stretch(from, to));
    }
    if let Some(points) = end {
        path.extend_from_slice(points);
    }
    path.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
    path.into_iter()
        .flat_map(|point| point.to_array())
        .collect()
}

/// Use the finished joins, since the next ramp may share the same node.
pub(super) fn show_roundabout_slips(slips: &sim::roundabout::SlipRoads) -> Shown {
    let graph = &slips.graph;
    let count = slips.ramps.len();
    let plural = if count == 1 { "" } else { "s" };
    let mut shown = Shown {
        note: format!("{count} slip road{plural} · {}", slips.layout.summary()),
        buildable: true,
        ..Shown::default()
    };
    for (roads, plan) in slips.ramps.iter().zip(&slips.layout.plans) {
        let first = graph.segment(roads[0]);
        let last = graph.segment(*roads.last().unwrap());
        let start = graph
            .in_edges(first.from)
            .iter()
            .find_map(|&incoming| graph.turn(incoming, first.forward[0]));
        let end = graph.turns(last.forward[0]).first();
        let path = lane_path(
            graph,
            roads,
            start.map(|turn| turn.path.points()),
            end.map(|turn| turn.path.points()),
        );
        shown.lines.push((path.len() / 2) as f32);
        shown.lines.extend(path);
        shown.line_kinds.extend([LANE_WIDTH, 1.0]);
        shown
            .styles
            .extend(road_style(first.lanes(), first.speed_limit));
        let along = |from, to| plan.line.stretch(from, to);
        lay_bridges(
            &mut shown.bridges,
            &plan.line,
            &plan.bridges,
            Lanes::one_way(1),
            None,
            along,
        );
        for slip in &plan.slips {
            let kerb = slip.kerb(graph);
            show_slip(graph, slip, kerb, shown.marks.len() / 3, &mut shown.slips);
            shown
                .slip_speeds
                .push(graph.segment(slip.segment).speed_limit);
            shown.marks.extend(mark(kerb, MARK_ON_ROAD));
        }
    }
    shown
}

/// The bar across the lane and the strip beside the road, from the
/// slip road out. Each piece may run the other way or have a different width.
fn show_slip(graph: &Graph, slip: &editor::Slip, kerb: Vec2, end: usize, slips: &mut Vec<f32>) {
    let centre = &graph.segment(slip.segment).centre;
    let out = (kerb - centre.point_at(slip.along)).normalize();
    let across = if slip.no_lane.is_some() { -out } else { out };
    let at = slips.len();
    slips.extend([0.0, end as f32, across.x, across.y]);
    for piece in slip.lane(graph) {
        let road = graph.segment(piece.segment);
        let (right, left) = road.lanes().kerbs();
        let half = LANE_WIDTH / 2.0;
        let offset = if piece.forward {
            right + half
        } else {
            -left - half
        };
        let (from, to) = (piece.from, piece.to);
        let mut points = road.line_between(offset, from.min(to), from.max(to));
        if from > to {
            points.reverse();
        }
        slips[at] += points.len() as f32;
        slips.extend(points.iter().flat_map(|point| [point.x, point.y]));
    }
}

pub(super) fn show(graph: &Graph, plan: &Plan, lanes: Lanes) -> Shown {
    let mut marks = mark(plan.curve.start(), anchor_mark(plan.start)).to_vec();
    marks.extend(mark(plan.curve.end(), anchor_mark(plan.end)));
    for crossing in &plan.crossings {
        marks.extend(mark(crossing.point, MARK_CROSSING));
    }
    for pass in &plan.passes {
        marks.extend(mark(pass.point, MARK_PASS));
    }
    if let Some(at) = plan.problem.and_then(|problem| problem.at()) {
        marks.extend(mark(at, MARK_PROBLEM));
    }
    let mut bridges = Vec::new();
    let along = |from: f32, to: f32| plan.line.stretch(from, to);
    lay_bridges(&mut bridges, &plan.line, &plan.bridges, lanes, None, along);
    let points = plan.line.points().iter().copied();
    let mut line: Vec<(Vec2, f32)> = points.zip(plan.heights()).collect();
    // A slip road is drawn from the kerb it leaves or joins, not from the
    // middle of the road.
    let mut slips = Vec::new();
    for slip in &plan.slips {
        let road = &graph.segment(slip.segment).centre;
        let kerb = slip.kerb(graph);
        let at = if slip.leaving { 0 } else { 3 };
        marks[at..at + 2].copy_from_slice(&kerb.to_array());
        show_slip(graph, slip, kerb, at / 3, &mut slips);
        let width = kerb.distance(road.point_at(slip.along));
        let inside = |&(point, _): &(Vec2, f32)| road.nearest_within(point, width).is_some();
        if slip.leaving {
            let height = line[0].1;
            let outside = line
                .iter()
                .position(|end| !inside(end))
                .unwrap_or(line.len());
            line.splice(..outside, [(kerb, height)]);
        } else {
            let height = line[line.len() - 1].1;
            let outside = line
                .iter()
                .rposition(|end| !inside(end))
                .map_or(0, |at| at + 1);
            line.splice(outside.., [(kerb, height)]);
        }
    }
    let too_short = matches!(plan.problem, Some(Problem::TooShort { .. }));
    Shown {
        bridges,
        too_short,
        bend: Some(plan.radius).filter(|radius| radius.is_finite() && !too_short),
        line: line
            .iter()
            .flat_map(|(point, _)| [point.x, point.y])
            .collect(),
        heights: line.iter().map(|&(_, height)| height).collect(),
        pass_label: pass_label(std::slice::from_ref(plan)),

        marks,
        slips,
        slip_speeds: plan
            .slips
            .iter()
            .map(|slip| graph.segment(slip.segment).speed_limit)
            .collect(),
        guide: plan
            .guide
            .map_or_else(Vec::new, |(from, to)| line_between(from, to).to_vec()),
        guides: lines_between(&plan.guides),
        links: plan
            .links
            .iter()
            .flat_map(|(points, new)| {
                let head = [points.len() as f32, f32::from(*new)];
                head.into_iter()
                    .chain(points.iter().flat_map(|point| [point.x, point.y]))
            })
            .collect(),
        note: plan.summary(),
        buildable: plan.problem.is_none(),
        ..Shown::default()
    }
}

/// A grid or a parallel road laid out for drawing. `about` is put before
/// the length when it can be built. Marks show where it joins the roads in
/// `graph`, and where any problem is.
pub(super) fn show_layout_with_lanes(
    graph: &Graph,
    layout: &Layout,
    about: &str,
    piece_lanes: &[Lanes],
    speed: f32,
) -> Shown {
    let mut lines = Vec::new();
    let mut line_kinds = Vec::new();
    let mut heights = Vec::new();
    let mut styles = Vec::new();
    let mut bridges = Vec::new();
    let mut marks = Vec::new();
    // A place on one of the roads that are there now.
    let on_a_road = |point: Vec2| graph.nearest_segment(point, 0.5).is_some();
    for (idx, plan) in layout.plans.iter().enumerate() {
        let lanes = piece_lanes.get(idx).copied().unwrap_or_default();
        heights.extend(plan.levels.map(f32::from));
        styles.extend(road_style(lanes, speed));
        let points = plan.line.points();
        lines.push(points.len() as f32);
        lines.extend(points.iter().flat_map(|point| [point.x, point.y]));
        line_kinds.push(lanes.width());
        line_kinds.push(f32::from(u8::from(lanes.backward == 0)));
        let along = |from: f32, to: f32| plan.line.stretch(from, to);
        lay_bridges(&mut bridges, &plan.line, &plan.bridges, lanes, None, along);
        for end in [plan.curve.start(), plan.curve.end()] {
            if on_a_road(end) {
                marks.extend(mark(end, MARK_ON_ROAD));
            }
        }
        for pass in &plan.passes {
            marks.extend(mark(pass.point, MARK_PASS));
        }
        for crossing in plan.crossings.iter().filter(|c| on_a_road(c.point)) {
            marks.extend(mark(crossing.point, MARK_CROSSING));
        }
    }
    let problem = layout.problem();
    if let Some(at) = problem.and_then(|problem| problem.at()) {
        marks.extend(mark(at, MARK_PROBLEM));
    }
    let note = match problem {
        Some(_) => layout.summary(),
        None => format!("{about} · {}", layout.summary()),
    };
    Shown {
        lines,
        line_kinds,
        pass_label: pass_label(&layout.plans),
        heights,
        styles,
        bridges,
        marks,
        note,
        too_short: matches!(problem, Some(Problem::TooShort { .. })),
        buildable: problem.is_none() && !layout.plans.is_empty(),
        ..Shown::default()
    }
}
