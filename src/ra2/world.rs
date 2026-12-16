use crate::core::{ActorId, Authority, Fact, Tick};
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
    Reach { cell: CellKey, xy: (i32, i32) },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Move { to: CellKey, mode: Mode },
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
#[derive(Clone, Debug, Default)]
pub struct World {
    pub tick: Tick,
    pub authority: Authority,
    pub actors: BTreeMap<ActorId, UnitFacts>,
    pub graph: Option<LocalGraph>,
}
