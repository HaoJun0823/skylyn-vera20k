use std::collections::BTreeSet;

pub type Tick = u64;
/// Assigned by the adapter; a raw entity handle is not a lifetime guarantee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorId {
    pub session: u64,
    pub native: i64,
    pub incarnation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TaskId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Domain {
    Production,
    Forces,
    Abilities,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupScope {
    Inside,
    Outside,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delegation {
    pub production: bool,
    pub forces: bool,
    pub abilities: bool,
    /// Native strategic super-weapon claim; independent of unit abilities.
    pub super_weapons: bool,
    pub group_scope: GroupScope,
}
impl Default for Delegation {
    fn default() -> Self {
        Self {
            production: false,
            forces: false,
            abilities: false,
            super_weapons: false,
            group_scope: GroupScope::Outside,
        }
    }
}
impl Delegation {
    pub fn domain_enabled(&self, domain: Domain) -> bool {
        match domain {
            Domain::Production => self.production,
            Domain::Forces => self.forces,
            Domain::Abilities => self.abilities,
        }
    }
    /// Unknown membership never expands the authorized set.
    pub fn allows_entity(&self, domain: Domain, grouped: Option<bool>) -> bool {
        self.domain_enabled(domain)
            && match (self.group_scope, grouped) {
                (GroupScope::Inside, Some(true)) | (GroupScope::Outside, Some(false)) => true,
                _ => false,
            }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Authority {
    pub epoch: u64,
    pub allowed: BTreeSet<(ActorId, Domain)>,
}
impl Authority {
    pub fn permits(&self, actor: ActorId, domain: Domain) -> bool {
        self.allowed.contains(&(actor, domain))
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resource {
    Actor(ActorId),
    /// Game-defined resource identity; e.g. transport seat or a factory line.
    Shared(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact<T> {
    Known(T),
    Unknown,
    Stale(T),
}
impl<T> Fact<T> {
    pub fn known(&self) -> Option<&T> {
        if let Self::Known(v) = self {
            Some(v)
        } else {
            None
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    RouteSupport,
    ExternalResource(Resource),
    Observation,
}
/// L3 can decide how to act; it cannot mint resource leases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActorOutput<A> {
    Step(A),
    Need(Need),
    Wait,
}
