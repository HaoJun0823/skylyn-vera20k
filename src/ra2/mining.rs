//! Individual mining task. Explicit refinery and haul limit are L1
//! constraints; choosing the safe observed mineral field is L3 autonomy.
//! A native return/harvest operation does not itself prove income.
use crate::core::{ActorId,Domain,Fact,Tick,Need,ActorOutput,TaskId};
use super::{l0,world::{World,CellKey,LocalIntent,Action}};
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum MiningPhase {
    Idle, Harvesting(CellKey), Returning(ActorId), Unloading(ActorId), OtherService,
}
#[derive(Clone,Debug)]
pub struct OrePost {
    pub cell:CellKey,
    pub xy:(u16,u16),
    /// Only current legally observed ore can be a native harvest target.
    pub ore:Fact<u8>,
    pub safe_reachable:Fact<bool>,
    /// Interpreted distance from field to the chosen refinery.
    pub haul:u32,
    pub workers:usize,
}
#[derive(Clone,Debug)]
pub struct RefineryRoute {
    /// Includes legal ownership/access, native delivery compatibility,
    /// current serviceability and a safe/reachable unloading route.
    pub usable:Fact<bool>,
    pub refinery_xy:(i32,i32),
    pub fields:BTreeMap<CellKey,OrePost>,
    pub deliveries:Fact<u64>,
}
#[derive(Clone,Debug)]
pub struct MinerFacts {
    pub harvest_supported:Fact<bool>,
    pub return_supported:Fact<bool>,
    pub cargo:Fact<u32>,
    pub capacity:Fact<u32>,
    pub phase:Fact<MiningPhase>,
    pub routes:BTreeMap<ActorId,RefineryRoute>,
}
#[derive(Clone,Debug)]
pub struct MiningFrame {
    pub observed_at:Tick,
    pub miners:BTreeMap<ActorId,MinerFacts>,
}
impl MiningFrame {
    pub fn current(world:&World)->Option<&Self> {
        world.mining.as_ref().filter(|m|m.observed_at==world.tick)
    }
    pub fn route(&self,actor:ActorId,refinery:ActorId)->Option<(&MinerFacts,&RefineryRoute)> {
        if actor==refinery || actor.session!=refinery.session {return None;}
        let miner=self.miners.get(&actor)?;
        let route=miner.routes.get(&refinery)?;
        Some((miner,route))
    }
}
pub fn eligible(world:&World,actor:ActorId,refinery:ActorId)->bool {
    if !world.authority.permits(actor,Domain::Forces)
        || !world.actors.get(&actor).is_some_and(|u|u.position.known().is_some()) {return false;}
    MiningFrame::current(world).and_then(|f|f.route(actor,refinery)).is_some_and(|(m,r)|
        m.harvest_supported.known()==Some(&true) && m.return_supported.known()==Some(&true)
        && r.usable.known()==Some(&true) && m.capacity.known().is_some_and(|&v|v>0)
        && m.cargo.known().zip(m.capacity.known()).is_some_and(|(a,b)|a<=b))
}
/// Existing native service cannot be interrupted by a new unrelated order.
pub(crate) fn service_blocked(world:&World,actor:ActorId)->bool {
    world.mining.as_ref().and_then(|f|f.miners.get(&actor).map(|m|(f,m)))
        .is_some_and(|(f,m)|f.observed_at!=world.tick ||
            !matches!(m.phase.known(),Some(MiningPhase::Idle|MiningPhase::Harvesting(_)|MiningPhase::Returning(_))))
}
fn field_usable(p:&OrePost,key:CellKey,max_haul:u32)->bool {
    p.cell==key && p.ore.known().is_some() && p.safe_reachable.known()==Some(&true) && p.haul<=max_haul
}
fn field(world:&World,actor:ActorId,route:&RefineryRoute,max_haul:u32,phase:MiningPhase)->Option<CellKey> {
    // Keep a valid native assignment rather than oscillating between nearby
    // fields due to small changes in a congestion score.
    if let MiningPhase::Harvesting(cell)=phase {
        if route.fields.get(&cell).is_some_and(|p|field_usable(p,cell,max_haul)) {return Some(cell);}
    }
    let xy=world.actors.get(&actor)?.xy?;
    let from=(u16::try_from(xy.0).ok()?,u16::try_from(xy.1).ok()?);
    route.fields.iter().filter(|&(cell,p)|field_usable(p,*cell,max_haul))
        .min_by_key(|(_,p)|l0::mining::ore_rank(from,p.xy,i32::try_from(p.haul).unwrap_or(i32::MAX),p.workers))
        .map(|(&cell,_)|cell)
}
pub(crate) fn choose(world:&World,actor:ActorId,refinery:ActorId,max_haul:u32)->ActorOutput<LocalIntent> {
    let result=(|| {
        if !eligible(world,actor,refinery) {return None;}
        let (m,r)=MiningFrame::current(world)?.route(actor,refinery)?;
        let (cargo,capacity,phase)=(*m.cargo.known()?,*m.capacity.known()?,*m.phase.known()?);
        match phase {
            MiningPhase::Unloading(b) if b==refinery =>return Some(ActorOutput::Wait),
            MiningPhase::OtherService|MiningPhase::Unloading(_)=>return Some(ActorOutput::Need(Need::Observation)),
            MiningPhase::Returning(b) if b==refinery && cargo>0=>return Some(ActorOutput::Wait),
            MiningPhase::Returning(_) if cargo>0=>return Some(ActorOutput::Step(LocalIntent::DeliverOre{refinery})),
            _=>{}
        }
        let chosen=field(world,actor,r,max_haul,phase);
        if cargo>=capacity || (cargo>0 && chosen.is_none()) {
            return Some(ActorOutput::Step(LocalIntent::DeliverOre{refinery}));
        }
        Some(match chosen {
            Some(cell) if phase==MiningPhase::Harvesting(cell)=>ActorOutput::Wait,
            Some(cell)=>ActorOutput::Step(LocalIntent::CollectOre{refinery,cell}),
            None=>ActorOutput::Need(Need::RouteSupport),
        })
    })();
    result.unwrap_or(ActorOutput::Need(Need::Observation))
}
/// L4 revalidates the method rather than trusting a previous L3 choice.
pub(crate) fn execute(world:&World,actor:ActorId,refinery:ActorId,max_haul:u32,intent:&LocalIntent)->Result<Action,Need> {
    match (choose(world,actor,refinery,max_haul),intent) {
        (ActorOutput::Step(LocalIntent::CollectOre{refinery:r,cell:c}),LocalIntent::CollectOre{refinery,cell})
            if r==*refinery && c==*cell=>Ok(Action::Harvest{refinery:r,cell:c}),
        (ActorOutput::Step(LocalIntent::DeliverOre{refinery:r}),LocalIntent::DeliverOre{refinery})
            if r==*refinery=>Ok(Action::ReturnOre{refinery:r}),
        _=>Err(Need::Observation),
    }
}
#[derive(Clone,Debug)]
pub(crate) struct MiningSample {
    task:TaskId, revision:u64, tick:Tick,
    cargo:u32, delivered:Option<u64>,
    target:Option<(i32,i32)>, position:(i32,i32), best:Option<u64>,
}
impl MiningSample {
    pub fn read(task:TaskId,revision:u64,world:&World,actor:ActorId,refinery:ActorId)->Option<Self> {
        let (miner,r)=MiningFrame::current(world)?.route(actor,refinery)?;
        let unit=world.actors.get(&actor)?;
        unit.position.known()?;
        let position=unit.xy?;
        let target=match *miner.phase.known()? {
            MiningPhase::Harvesting(cell)=>r.fields.get(&cell).map(|f|(i32::from(f.xy.0),i32::from(f.xy.1))),
            MiningPhase::Returning(b) if b==refinery=>Some(r.refinery_xy),
            _=>None
        };
        Some(Self{task,revision,tick:world.tick,cargo:*miner.cargo.known()?,
            delivered:r.deliveries.known().copied(),target,position,
            best:target.map(|t|l0::distance(position,t))})
    }
    pub fn advance(&self,next:&mut Self)->bool {
        if self.task!=next.task || self.revision!=next.revision || next.tick<=self.tick
            || next.tick-self.tick>120 {return false;}
        let cargo_progress=next.cargo>self.cargo; // decrease alone is not delivery
        let deposited=self.delivered.zip(next.delivered).is_some_and(|(a,b)|b>a);
        let approached=self.target==next.target && self.position!=next.position
            && self.best.zip(next.best).is_some_and(|(old,new)|new<old);
        if self.target==next.target {
            next.best=self.best.zip(next.best).map(|(a,b)|a.min(b)).or(next.best);
        }
        cargo_progress || deposited || approached
    }
}
