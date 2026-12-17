//! Pair-specific transport contract. No aggregate mobility or inferred seats.
//! Native observations must establish boarding and delivery independently.
use crate::core::*;
use super::world::*;
use std::collections::BTreeMap;

#[derive(Clone,Debug)]
pub struct Passage {
    pub compatible: Fact<bool>,
    pub seat_available: Fact<bool>,
    pub aboard: Fact<bool>,
    pub boarding_ready: Fact<bool>,
    pub pickup: Fact<CellKey>,
    pub dropoff: Fact<CellKey>,
    pub unload_ready: Fact<bool>,
    pub delivered: Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct TransportFrame {
    pub observed_at: Tick,
    pub pairs: BTreeMap<(ActorId,ActorId,CellKey),Passage>,
}
pub fn passage(w:&World,p:ActorId,c:ActorId,d:CellKey)->Option<&Passage>{
    if p==c || p.session!=c.session || !w.authority.permits(p,Domain::Forces)
        || !w.authority.permits(c,Domain::Forces){return None;}
    w.transport.as_ref().filter(|f|f.observed_at==w.tick)?.pairs.get(&(p,c,d))
}
pub fn eligible(w:&World,p:ActorId,c:ActorId,d:CellKey)->bool{
    passage(w,p,c,d).is_some_and(|f|f.compatible.known()==Some(&true)
        && f.seat_available.known()==Some(&true) && f.aboard.known()==Some(&false)
        && f.delivered.known()==Some(&false) && f.pickup.known().is_some()
        && f.dropoff.known().is_some())
}
pub(crate) fn choose(w:&World,actor:ActorId,g:&Goal)->ActorOutput<LocalIntent>{
    let (p,c,d,carrier)=match *g {
        Goal::Ride{carrier,destination}=>(actor,carrier,destination,false),
        Goal::Carry{passenger,destination}=>(passenger,actor,destination,true),
        _=>return ActorOutput::Need(Need::Observation),
    };
    let Some(f)=passage(w,p,c,d) else{return ActorOutput::Need(Need::Observation);};
    if f.compatible.known()!=Some(&true){return ActorOutput::Need(Need::Observation);}
    if f.delivered.known()==Some(&true){return ActorOutput::Wait;}
    let Some(&aboard)=f.aboard.known() else{return ActorOutput::Need(Need::Observation);};
    let travel=|to:CellKey| {
        if w.actors.get(&actor).is_some_and(|u|u.position.known()==Some(&to)){
            ActorOutput::Wait
        }else{ActorOutput::Step(LocalIntent::Travel{to,mode:Mode::Native})}
    };
    if carrier {
        if aboard {
            if f.unload_ready.known()==Some(&true) {
                return ActorOutput::Step(LocalIntent::Unload{passenger:p,destination:d});
            }
            return f.dropoff.known().copied().map(travel).unwrap_or(ActorOutput::Need(Need::RouteSupport));
        }
        if f.seat_available.known()!=Some(&true){return ActorOutput::Need(Need::Observation);}
        return f.pickup.known().copied().map(travel).unwrap_or(ActorOutput::Need(Need::RouteSupport));
    }
    if aboard{return ActorOutput::Wait;}
    if f.seat_available.known()!=Some(&true){return ActorOutput::Need(Need::Observation);}
    if f.boarding_ready.known()==Some(&true){
        ActorOutput::Step(LocalIntent::Board{carrier:c})
    }else{f.pickup.known().copied().map(travel).unwrap_or(ActorOutput::Need(Need::RouteSupport))}
}
pub(crate) fn evidence(w:&World,a:ActorId,g:&Goal)->Evidence{
    let (p,c,d)=match *g{
        Goal::Ride{carrier,destination}=>(a,carrier,destination),
        Goal::Carry{passenger,destination}=>(passenger,a,destination),
        _=>return Evidence::Unknown,
    };
    match passage(w,p,c,d){
        Some(f) if f.delivered.known()==Some(&true) && f.aboard.known()==Some(&false)=>Evidence::Satisfied,
        Some(f) if f.compatible.known()==Some(&true)=>Evidence::Pending,
        _=>Evidence::Unknown,
    }
}

pub(crate) fn service_blocked(w:&World,a:ActorId)->bool{
    w.transport.as_ref().is_some_and(|frame|frame.pairs.iter().any(|(&(p,c,_),f)|
        (p==a||c==a) && (frame.observed_at!=w.tick || f.aboard.known()!=Some(&false))))
}

/// Persistent L2 quarantine for a submitted boarding/unloading attempt.
/// A native false return is not evidence of no effect.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TransitAttempt {
    pub passenger:ActorId,pub carrier:ActorId,pub destination:CellKey,
    pub task:TaskId,pub revision:u64,pub tick:Tick,pub unloading:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Settlement { Boarded, Delivered, NoEffect }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TransitReceipt {pub attempt:TransitAttempt,pub observed_at:Tick,pub effect:Settlement}
#[derive(Default)]
pub(crate) struct TransitBook {pending:Vec<TransitAttempt>, onboard:Vec<TransitAttempt>}
impl TransitBook {
    pub fn blocked(&self,a:ActorId)->bool{
        self.pending.iter().any(|p|p.passenger==a||p.carrier==a)
    }
    pub fn reserved(&self,a:ActorId)->bool{self.blocked(a)||self.onboard.iter().any(|p|p.passenger==a||p.carrier==a)}
    pub fn pending(&self)->&[TransitAttempt]{&self.pending}
    pub fn record(&mut self,a:TransitAttempt){self.pending.push(a);}
    pub fn reconcile(&mut self,w:&World){
        let mut settled=Vec::new();
        self.pending.retain(|a| {
            let receipt=w.transit_receipts.iter().find(|r|r.attempt==*a && r.observed_at>a.tick
                && r.observed_at<=w.tick && match r.effect {
                    Settlement::NoEffect=>true,
                    Settlement::Boarded=>!a.unloading && passage(w,a.passenger,a.carrier,a.destination)
                        .is_some_and(|f|f.aboard.known()==Some(&true)),
                    Settlement::Delivered=>a.unloading && passage(w,a.passenger,a.carrier,a.destination)
                        .is_some_and(|f|f.aboard.known()==Some(&false)&&f.delivered.known()==Some(&true)),
                });
            if let Some(r)=receipt {settled.push(*r);false}else{true}
        });
        for r in settled {
            match r.effect {
                Settlement::Boarded=>self.onboard.push(r.attempt),
                Settlement::Delivered=>self.onboard.retain(|a|a.passenger!=r.attempt.passenger||a.carrier!=r.attempt.carrier),
                Settlement::NoEffect=>{}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_frames_and_wrong_receipts_do_not_release_attempt(){
        let p=ActorId{session:1,native:1,incarnation:1};
        let c=ActorId{native:2,..p};
        let a=TransitAttempt{passenger:p,carrier:c,destination:CellKey(9),task:TaskId(1),revision:1,tick:10,unloading:false};
        let mut book=TransitBook::default();book.record(a);
        let mut w=World{tick:20,..World::default()};
        book.reconcile(&w);assert!(book.reserved(p)&&book.reserved(c));
        w.transit_receipts.push(TransitReceipt{attempt:TransitAttempt{revision:2,..a},observed_at:20,effect:Settlement::NoEffect});
        book.reconcile(&w);assert!(book.reserved(p));
        w.transit_receipts.push(TransitReceipt{attempt:a,observed_at:20,effect:Settlement::NoEffect});
        book.reconcile(&w);assert!(!book.reserved(p)&&!book.reserved(c));
    }
}
