//! The parts a vehicle is made of. A vehicle is an entity carrying all four.

use crate::catalogue::Area;
use crate::graph::{EdgeId, Segment};
use crate::idm::{self, IdmParams, Leader};

/// The edges the vehicle drives, in order, and how far along them it is.
///
/// The edge it is on is the lane it is in, and the next is the lane that its
/// lane leads to on the next road. Further on, an edge stands for any lane of
/// its road: which one is settled as the vehicle gets there.
#[derive(Clone, Debug)]
pub struct Route {
    /// Derived from the vehicle class, including when a town loads.
    pub(crate) bus: bool,
    pub edges: Vec<EdgeId>,
    /// Index into `edges` of the edge the vehicle is on.
    pub leg: usize,
    /// Where on the last edge the vehicle leaves through a gate or pulls
    /// into a drive. `None` drives on to the end of the lane and leaves there.
    pub stop: Option<f32>,
    /// A building destination, even if the building has since come down.
    pub(crate) drive: Option<crate::world::Driveway>,
    /// Through traffic leaves without parking. Restored from the town's crossings.
    pub(crate) gate_exit: bool,
    /// Where this driver merged out of a narrowing lane. Keep it through
    /// the following road so the two queues take turns (art. 12bis).
    pub(crate) let_in: Option<crate::graph::NodeId>,
}

impl Route {
    /// The edge the vehicle is on.
    pub fn edge(&self) -> EdgeId {
        self.edges[self.leg]
    }

    /// The edge the vehicle takes at the end of this one, if any.
    pub fn next(&self) -> Option<EdgeId> {
        self.edges.get(self.leg + 1).copied()
    }

    /// The edge the vehicle came from, if it has changed edge yet.
    pub fn previous(&self) -> Option<EdgeId> {
        self.leg.checked_sub(1).map(|leg| self.edges[leg])
    }
}

/// Kind of vehicle on the road, setting its length and driving agility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VehicleClass {
    /// Passenger car (commuters and shoppers): 4.5 m, agile.
    #[default]
    Car,
    /// Delivery van (food, fish, copper goods): 6.5 m.
    Van,
    /// Heavy freight truck (grain, ore, steel): 10.5 m, slower to accelerate.
    Truck,
    /// A city bus carries up to sixteen commuters.
    Bus,
}

impl VehicleClass {
    pub const ALL: [VehicleClass; 4] = [
        VehicleClass::Car,
        VehicleClass::Van,
        VehicleClass::Truck,
        VehicleClass::Bus,
    ];

    /// Bumper-to-bumper length, m.
    pub fn length(self) -> f32 {
        match self {
            VehicleClass::Car => 4.5,
            VehicleClass::Van => 6.5,
            VehicleClass::Truck => 10.5,
            VehicleClass::Bus => 10.,
        }
    }

    /// Usual pace as a share of the speed a car would aim for.
    pub fn speed_factor(self) -> f32 {
        match self {
            VehicleClass::Car => 1.0,
            VehicleClass::Van => 0.9,
            VehicleClass::Truck => 0.78,
            VehicleClass::Bus => 0.95,
        }
    }

    /// Free road speed in m/s. Trucks weigh over 7.5 t, cars and vans
    /// under 3.5 t. A truck keeps its usual pace if that is slower.
    pub(crate) fn desired_speed(self, road: &Segment) -> f32 {
        let usual = road.speed_limit * self.speed_factor();
        if self != Self::Truck {
            return usual;
        }
        // Art. 11.3.2° also exempts roads with two lanes each way
        // separated by markings. Expressways have one segment per side.
        let lanes = road.lanes().kind();
        let wide = lanes.forward >= 2 && lanes.backward != 1;
        match road.area() {
            Area::Town => usual,
            Area::Country if !wide => usual.min(60.0 / 3.6),
            Area::Country | Area::Motorway => usual.min(90.0 / 3.6),
        }
    }

    /// Acceleration as a share of a passenger car's acceleration.
    pub fn accel_factor(self) -> f32 {
        match self {
            VehicleClass::Car => 1.0,
            VehicleClass::Van => 0.85,
            VehicleClass::Truck => 0.65,
            VehicleClass::Bus => 0.8,
        }
    }

    /// Numeric code sent to the renderer: 0 = car, 1 = van, 2 = truck, 3 = bus.
    pub fn code(self) -> f32 {
        match self {
            VehicleClass::Car => 0.0,
            VehicleClass::Van => 1.0,
            VehicleClass::Truck => 2.0,
            VehicleClass::Bus => 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// Distance of the front bumper from the start of the current edge, m.
    pub pos: f32,
    pub speed: f32,
    /// How far to the right of the middle of its lane the vehicle is, m.
    /// Not zero only while it moves over after changing lanes.
    pub shift: f32,
    /// Whether this is a car, delivery van or heavy freight truck.
    pub class: VehicleClass,
}

impl Motion {
    /// How this vehicle would accelerate behind the given leader.
    pub(crate) fn acceleration(
        self,
        mut params: IdmParams,
        desired: f32,
        leader: Option<Leader>,
    ) -> f32 {
        params.max_accel *= self.class.accel_factor();
        idm::acceleration(&params, self.speed, desired, leader)
    }

    /// Bumper-to-bumper length of this vehicle, m.
    pub fn length(self) -> f32 {
        self.class.length()
    }
}

/// Whether, and where, a driver holds back for the junction ahead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    /// They go on through it.
    #[default]
    Goes,
    /// They stop at the line.
    AtLine,
    /// They wait inside it to turn left or back, short of the way of those
    /// they give way to (art. 14.1).
    Inside,
}

impl Hold {
    /// The order a save keeps them in.
    pub const ALL: [Hold; 3] = [Hold::Goes, Hold::AtLine, Hold::Inside];

    /// Whether the driver holds back at all.
    pub fn holds_back(self) -> bool {
        self != Hold::Goes
    }
}

/// How the driver stands with the junction ahead.
#[derive(Clone, Copy, Debug, Default)]
pub struct GiveWay {
    /// How the driver held back for the junction in the last step.
    pub hold: Hold,
    /// The step in which the vehicle came to a stand to give way. Kept until
    /// it has driven through.
    pub waiting_since: Option<u64>,
    /// The step since which the vehicle has stood stuck at the end of its
    /// lane: in one that does not lead its way, waiting to move over, or
    /// waiting for room on the lane it leaves the junction by.
    pub stuck_since: Option<u64>,
    /// Whether the vehicle has come to a stand at the line, as a stop sign
    /// asks.
    pub stopped: bool,
}

/// One edge that a vehicle drove along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub edge: EdgeId,
    /// From coming onto the edge to being through the junction at its end,
    /// or to the end of the trip, s.
    pub seconds: f32,
    /// How much of the edge was driven, as a fraction of its length. Less
    /// than 1 on the edges that the trip started and ended on.
    pub share: f32,
}

#[derive(Clone, Debug)]
pub struct Trip {
    pub spawn_tick: u64,
    /// The step in which the vehicle came onto the edge it is on.
    pub entered_tick: u64,
    /// How much of that edge it drives, as a fraction of its length.
    pub share: f32,
    /// The edges driven to their end so far.
    pub legs: Vec<Leg>,
}
