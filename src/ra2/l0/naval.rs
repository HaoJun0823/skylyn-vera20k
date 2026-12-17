//! Maritime observation memory adapted from legacy assist/naval.rs.
//! Remembered contacts and unexplained damage are search evidence only.
use crate::core::{ActorId,Fact,Tick};
use std::collections::{BTreeMap,BTreeSet};
pub type Cell=(u16,u16);
#[derive(Clone,Debug)]
pub struct Contact {pub cell:Cell,pub seen:Tick}
#[derive(Clone,Debug)]
pub struct HullSample {pub cell:Cell,pub hp:Fact<i32>,pub water:Fact<bool>,
    pub sensed:Fact<bool>,pub explained:Fact<bool>}
#[derive(Clone,Debug)]
pub struct MaritimeFrame {
    pub observed_at:Tick,
    pub visible_hostile:BTreeMap<ActorId,Cell>,
    pub own:BTreeSet<ActorId>,
    pub hulls:BTreeMap<ActorId,HullSample>,
    pub swept:BTreeSet<Cell>,
}
#[derive(Default)]
pub struct MaritimeMemory {
    last:Option<Tick>,
    contacts:BTreeMap<ActorId,Contact>,
    unexplained:BTreeMap<Cell,(Cell,Tick)>,
    hp:BTreeMap<ActorId,i32>,
}
impl MaritimeMemory {
    pub fn observe(&mut self,now:Tick,f:&MaritimeFrame){
        if f.observed_at!=now{return;}
        if self.last.is_some_and(|t|now<t){*self=Self::default();}
        if self.last.is_some_and(|t|now-t<15){return;}
        self.last=Some(now);
        for (&id,&cell) in &f.visible_hostile{
            if !f.own.contains(&id){self.contacts.insert(id,Contact{cell,seen:now});}
        }
        let mut hp=BTreeMap::new();
        for (&id,h) in &f.hulls{
            if !f.own.contains(&id)||h.water.known()!=Some(&true){continue;}
            let Some(&v)=h.hp.known() else{continue;};
            if v<=0{continue;}
            hp.insert(id,v);
            if self.hp.get(&id).is_some_and(|&old|v<old)
                &&h.sensed.known()==Some(&false)&&h.explained.known()==Some(&false){
                self.unexplained.insert((h.cell.0/24,h.cell.1/24),(h.cell,now));
            }
        }
        self.hp=hp;
        self.contacts.retain(|id,c|!f.own.contains(id)&&now.saturating_sub(c.seen)<=5400
            &&(now.saturating_sub(c.seen)<=180||!f.swept.contains(&c.cell)));
        self.unexplained.retain(|_,(cell,seen)|now.saturating_sub(*seen)<=1800
            &&(now.saturating_sub(*seen)<=180||!f.swept.contains(cell)));
    }
    /// Only locations, deliberately no attackable entity IDs.
    pub fn search_cells(&self,now:Tick)->BTreeSet<Cell>{
        self.contacts.values().filter(|c|now>=c.seen&&now-c.seen<=5400).map(|c|c.cell)
            .chain(self.unexplained.values().filter(|(_,t)|now>=*t&&now-*t<=1800).map(|(c,_)|*c)).collect()
    }
}
/// Legacy bounded water posts; unknown terrain never counts as water.
pub fn water_posts(at:Cell,long:bool,known_water:impl Fn(Cell)->bool)->Vec<Cell>{
    let mut result=BTreeSet::new();
    for r in [1i32,2,4,6,8,10,12,16,20,24]{
        if !long&&r>12{break;}
        let d=if r>12{r*2/3}else{r};
        for (dx,dy) in [(r,0),(-r,0),(0,r),(0,-r),(d,d),(-d,d),(d,-d),(-d,-d)]{
            if let (Ok(x),Ok(y))=(u16::try_from(i32::from(at.0)+dx),u16::try_from(i32::from(at.1)+dy)){
                if known_water((x,y)){result.insert((x,y));}
            }
        }
    }
    result.into_iter().collect()
}
pub fn shore_connection(entries:&[Cell],posts:&[Cell],target:Cell,reach:i32,min_distance:i32,
    safe_connected:impl Fn(Cell,Cell)->Fact<bool>)->bool{
    reach>1&&posts.iter().any(|&p|{
        let d=i32::from(p.0.abs_diff(target.0).max(p.1.abs_diff(target.1)));
        d>min_distance&&d<=reach-1&&entries.iter().any(|&e|safe_connected(e,p).known()==Some(&true))
    })
}

#[derive(Clone,Debug)]
pub struct SearchPost {
    pub cell:crate::ra2::world::CellKey,
    pub xy:Cell,
    pub detector:Fact<bool>,
    pub reachable:Fact<bool>,
    pub safe:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct SearchSurvey {
    pub observed_at:Tick,
    pub posts:BTreeMap<ActorId,Vec<SearchPost>>,
}
pub fn search_candidates(w:&crate::ra2::world::World,m:&MaritimeMemory,s:&SearchSurvey)
    ->Vec<(ActorId,crate::ra2::world::CellKey,Cell)>{
    use crate::core::Domain;
    use crate::ra2::world::Mode;
    if s.observed_at!=w.tick{return vec![];}
    // A detector survey alone must not turn an arbitrary land actor into a
    // naval search unit. Require a same-tick maritime observation that
    // identifies the actor as ours and confirms it is currently afloat.
    let Some(maritime)=w.maritime.as_ref().filter(|f|f.observed_at==w.tick) else {
        return vec![];
    };
    let cells=m.search_cells(w.tick);
    let mut result=Vec::new();
    for (&actor,posts) in &s.posts{
        let Some(u)=w.actors.get(&actor) else{continue;};
        let Some(hull)=maritime.hulls.get(&actor) else{continue;};
        if !maritime.own.contains(&actor)||hull.water.known()!=Some(&true)
            ||!w.authority.permits(actor,Domain::Forces)||u.position.known().is_none()
            ||!u.movement.known().is_some_and(|m|m.contains(&Mode::Native)){continue;}
        let Some(xy)=u.xy else{continue;};
        for p in posts{
            if cells.contains(&p.xy)&&[&p.detector,&p.reachable,&p.safe].iter().all(|f|f.known()==Some(&true)){
                let d=super::distance(xy,(i32::from(p.xy.0),i32::from(p.xy.1)));
                result.push((d,actor,p.cell,p.xy));
            }
        }
    }
    result.sort_unstable();result.dedup();
    result.into_iter().map(|(_,a,c,xy)|(a,c,xy)).collect()
}


/// Search-task completion is based on an explicit swept-area observation,
/// never on arrival alone. Stale or missing maritime observations preserve
/// the movement evidence without promoting it to search completion.
pub fn search_task_evidence(
    now: Tick,
    target: Cell,
    frame: Option<&MaritimeFrame>,
    movement: crate::core::Evidence,
) -> crate::core::Evidence {
    if frame.is_some_and(|f| f.observed_at == now && f.swept.contains(&target)) {
        crate::core::Evidence::Satisfied
    } else if movement == crate::core::Evidence::Satisfied {
        crate::core::Evidence::Pending
    } else {
        movement
    }
}


/// Return only targets that are positively visible to this actor in the
/// current maritime and combat observations. Historical contacts remain
/// search evidence and are never promoted to fire authorization.
pub fn visible_fire_targets(
    w: &crate::ra2::world::World,
    actor: ActorId,
) -> Vec<(ActorId, Cell)> {
    use crate::core::Domain;
    use crate::ra2::combat::{CombatFrame, TargetPresence};
    use crate::ra2::world::Mode;

    let Some(maritime) = w.maritime.as_ref().filter(|f| f.observed_at == w.tick) else {
        return Vec::new();
    };
    let Some(combat) = CombatFrame::current(w) else {
        return Vec::new();
    };
    let Some(unit) = w.actors.get(&actor) else {
        return Vec::new();
    };
    let Some(hull) = maritime.hulls.get(&actor) else {
        return Vec::new();
    };
    if !maritime.own.contains(&actor)
        || hull.water.known() != Some(&true)
        || !w.authority.permits(actor, Domain::Forces)
        || unit.position.known().is_none()
        || !unit.movement.known().is_some_and(|m| m.contains(&Mode::Native))
    {
        return Vec::new();
    }

    if !combat.actors.contains_key(&actor) {
        return Vec::new();
    };
    let mut targets = Vec::new();
    for (&target, &cell) in &maritime.visible_hostile {
        if target.session != actor.session || maritime.own.contains(&target) {
            continue;
        }
        let Some(TargetPresence::Hostile { xy, .. }) = combat.targets.get(&target) else {
            continue;
        };
        if *xy != (i32::from(cell.0), i32::from(cell.1)) {
            continue;
        }
        let Some(contact) = combat.contact(actor, target) else {
            continue;
        };
        if contact.compatible.known() == Some(&true)
            && contact.in_range.known() == Some(&true)
        {
            targets.push((target, cell));
        }
    }
    targets.sort_unstable();
    targets
}
