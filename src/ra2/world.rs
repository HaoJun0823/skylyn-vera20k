use crate::core::{ActorId, Authority, Fact, Tick};
use super::production::{DecisionId, LineId, ProductType, ProductionFacts, Ticket};
use super::combat::{CombatFrame, Risk};
use super::economy::EconomicFrame;
use super::mining::MiningFrame;
use std::collections::{BTreeMap, BTreeSet};

/// Opaque RA2 cell reference. Its raw encoding is confined to the adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellKey(pub i64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Native,
    Ground,
    Flight,
    Burrow,
}
#[derive(Clone, Debug)]
pub struct UnitFacts {
    pub position: Fact<CellKey>,
    pub xy: Option<(i32, i32)>,
    /// Live available modes, not an unconditional union of all potential modes.
    pub movement: Fact<BTreeSet<Mode>>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Launch { ability: super::ability::AbilityId, target: CellKey },
    Reach { cell: CellKey, xy: (i32, i32) },
    Produce { decision: DecisionId },
    Capture { target: ActorId },
    Pack,
    Breach { target: ActorId },
    Screen { target: ActorId },
    Ride { carrier: ActorId, destination: CellKey },
    Carry { passenger: ActorId, destination: CellKey },
    Harvest { refinery: ActorId, max_haul: u32 },
    Attack { target: ActorId, risk: Risk },
    Guard { anchor: Option<(i32,i32)> },
    /// Explicit destination and protected lifetime identity; the escort never
    /// takes command of the protectee.
    Escort { protectee: ActorId, destination: CellKey, xy: (i32,i32), risk: Risk },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalIntent {
    Travel { to: CellKey, mode: Mode },
    Engage { target: ActorId, risk: Risk, guard: bool },
    Standby,
    EvadeControl { to:CellKey },
    CounterControl { target:ActorId },
    Crush { target:ActorId,to:CellKey },
    Breach { wall: CellKey },
    Pack,
    Capture { target: ActorId },
    Board { carrier: ActorId },
    Unload { passenger: ActorId, destination: CellKey },
    CollectOre { refinery: ActorId, cell: CellKey },
    DeliverOre { refinery: ActorId },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Launch { attempt: super::ability::LaunchAttempt },
    Deploy { attempt: super::expansion::DeployAttempt },
    Move { to: CellKey, mode: Mode },
    Attack { target: ActorId },
    Hold,
    Breach { wall: CellKey },
    Pack,
    Capture { target: ActorId },
    Board { carrier: ActorId },
    Unload { passenger: ActorId, destination: CellKey },
    Harvest { refinery: ActorId, cell: CellKey },
    ReturnOre { refinery: ActorId },
    Place { attempt: super::placement_job::PlacementAttempt },
    Produce { ticket: Ticket, product: ProductType, line: LineId },
}
/// Explicit local route fixture. Its edges encode verified possible
/// transitions for a mode. The current VERA20K adapter does NOT populate this
/// graph and does NOT implement flight/burrow switching. Native pathfinding
/// handles a direct Move. The graph tests L3's planning boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub from: CellKey,
    pub to: CellKey,
    pub mode: Mode,
    pub cost: u64,
}
#[derive(Clone, Debug, Default)]
pub struct LocalGraph {
    pub edges: Vec<Edge>,
}
/// Verified current per-actor ground projection. The adapter only includes
/// cells proven legal and acceptable for this actor's current movement zone.
/// Keys must be native cell references, not fabricated coordinate encodings.
#[derive(Clone, Debug)]
pub struct GroundProjection {
    pub observed_at: Tick,
    pub native_walk_stalled: bool,
    pub extent: (u16, u16),
    pub posts: BTreeMap<(u16,u16), CellKey>,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub tick: Tick,
    pub assist: Option<super::lifecycle::Frame>,
    pub chrono: Option<super::chrono_ops::Frame>,
    pub abilities: Option<super::ability::AbilityFrame>,
    pub native_orders: BTreeMap<ActorId,super::native_orders::OrderFrame>,
    pub shield_ops: BTreeMap<super::shield_ops::Key,super::shield_ops::Frame>,
    pub super_area: Option<super::super_ops::AreaFrame>,
    pub maritime: Option<super::l0::naval::MaritimeFrame>,
    pub authority: Authority,
    pub actors: BTreeMap<ActorId, UnitFacts>,
    pub graph: Option<LocalGraph>,
    pub production: ProductionFacts,
    pub combat: Option<CombatFrame>,
    pub micro: BTreeMap<ActorId, super::micro::MicroFrame>,
    pub special: BTreeMap<ActorId, super::special::SpecialFrame>,
    pub raid: Option<super::raid::RaidFrame>,
    pub ordinary: Option<super::l0::ordinary_policy::OrdinaryFrame>,
    pub asset_ops: Option<super::l0::asset_policy::AssetFrame>,
    pub yard_recovery: Option<super::l0::asset_recovery_policy::YardRecoveryFrame>,
    pub role_survey: Option<super::composition::RoleSurvey>,
    pub composition: Option<super::composition::CompositionFrame>,
    pub economic: Option<EconomicFrame>,
    pub mining: Option<MiningFrame>,
    pub transport: Option<super::transport::TransportFrame>,
    pub screen: Option<super::screen::ScreenFrame>,
    pub breach: Option<super::breach::BreachFrame>,
    pub recovery: Option<super::recovery::RecoveryFrame>,
    pub deploy: Option<super::expansion::DeployFrame>,
    pub deploy_receipts: Vec<super::expansion::DeployReceipt>,
    pub pack_receipts: Vec<super::recovery::PackReceipt>,
    pub capture: Option<super::capture::CaptureFrame>,
    pub capture_receipts: Vec<super::capture::CaptureReceipt>,
    pub transit_receipts: Vec<super::transport::TransitReceipt>,
    pub ground_projections: BTreeMap<ActorId, GroundProjection>,
    pub walk_safety: BTreeMap<ActorId, super::walk::WalkFrame>,
}
