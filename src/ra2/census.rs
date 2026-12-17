//! Current own-assets ledger, adapted from assist/census.rs. Rule facts and
//! observed lifetime identities are distinct from L2 availability. Never
//! read an unseen enemy store, invent a native orderable actor, or spend.
use crate::core::{ActorId,Domain,Fact,Tick};
use super::{combat::{CombatFrame,TargetPresence},composition::Weights,economy::Role,
    l0::{roles::{self,ObjectKind,FactoryKind,RuleUnit},site_risk::{Cell,cell_distance}},
    production::{ProductType,LineId},world::{World,Mode}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_OWN:usize=4096;
pub const MAX_VISIBLE:usize=4096;
pub const MAX_TYPES:usize=4096;
pub const MAX_LINES:usize=64;
pub const ROLE_FLOOR:u16=250;
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum Slot{Building,Infantry,Vehicle,Aircraft,Ship}
impl Slot{pub fn index(self)->usize{match self{Self::Building=>0,Self::Infantry=>1,Self::Vehicle=>2,Self::Aircraft=>3,Self::Ship=>4}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Presence{Field(Cell),FactoryHandoff{factory:ActorId,cell:Cell},Limbo}
#[derive(Clone,Debug)]
pub struct TypeFacts{
    pub rules:RuleUnit,
    pub strength:Fact<i32>,
    pub house_cost:Fact<i32>,
    pub yard:Fact<bool>,
    pub foreign_yard:Fact<bool>,
    pub deploys_into:Fact<Option<ProductType>>,
    pub repair_bay:Fact<bool>,
    pub strike_site:Fact<bool>,
    /// Fly locomotor, jumpjet or balloon movement (not merely category Aircraft).
    pub airborne:Fact<bool>,
    pub irreplaceable:Fact<bool>,
    pub weights:Fact<Weights>,
    pub gunner:Fact<bool>,
    /// Actual rule-derived role of this enemy armour/category, if any.
    pub counter:Fact<Option<usize>>,
}
#[derive(Clone,Debug)]
pub struct OwnRecord{
    pub product:ProductType,
    pub presence:Presence,
    pub health:Fact<i32>,
    pub orderable:Fact<bool>,
    pub hand_owned:Fact<bool>,
    /// Capture, enter, grind/Eaten, repair, sabotage, or native service.
    pub in_service:Fact<bool>,
    /// Effective native destination or target present, not a cached command.
    pub busy:Fact<bool>,
    /// Gunner actors use their current effective weapon, never a future passenger.
    pub active_weights:Fact<Weights>,
    pub aa_output:Fact<u32>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub enum LineKind{Building,Defense,Infantry,Vehicle,Aircraft,Ship}
#[derive(Clone,Debug)]
pub struct LineRecord{
    pub kind:LineKind,
    pub product:Fact<Option<ProductType>>,
    pub ready:Fact<Option<ProductType>>,
    pub queued:Fact<usize>,
    pub suspended:Fact<bool>,
}
impl LineRecord{
    pub fn busy(&self)->Option<bool>{
        Some(self.product.known()?.is_some()||self.ready.known()?.is_some()
            ||*self.queued.known()? >0||*self.suspended.known()?)
    }
}
#[derive(Clone,Debug)]
pub struct CensusFrame{
    pub observed_at:Tick,pub session:u64,
    pub complete_own:Fact<bool>,
    pub complete_visible:Fact<bool>,
    pub complete_lines:Fact<bool>,
    pub types:BTreeMap<ProductType,TypeFacts>,
    pub own:BTreeMap<ActorId,OwnRecord>,
    /// Exact visible identities only, type must resolve against current rules.
    pub visible:BTreeMap<ActorId,ProductType>,
    /// Actual native lines, not one synthetic queue per building.
    pub lines:BTreeMap<LineId,LineRecord>,
    pub enemy_houses:Fact<usize>,
}
#[derive(Clone,Debug)]
pub struct Unit{
    pub product:ProductType,pub slot:Slot,pub presence:Presence,
    pub health_permille:u16,pub points:u32,pub tier:usize,
    pub combat:bool,pub ground:bool,pub available:bool,pub main_available:bool,
}
#[derive(Clone,Debug)]
pub struct Census{
    pub observed_at:Tick,pub session:u64,
    /// All owned stock, including hand-owned, limbo and delivery.
    pub counts:[usize;5],pub by_type:BTreeMap<ProductType,usize>,
    /// Physical field stock, not native planned products or factory handoff.
    pub live:BTreeMap<Role,usize>,
    pub units:BTreeMap<ActorId,Unit>,
    pub fighters:usize,pub idle:usize,pub limbo:usize,pub handoffs:usize,
    pub available_fighters:usize,pub available_ground:usize,pub available_points:u64,
    pub tiers:[[usize;3];5],pub able:[u32;7],pub threat:[u32;7],
    pub mobile_aa:BTreeSet<ActorId>,
    pub yards:BTreeMap<ActorId,Cell>,pub refinery_cells:BTreeMap<ActorId,Cell>,
    pub repair_sites:BTreeMap<ActorId,Cell>,pub yard_makers:usize,
    pub anchor:Option<Cell>,pub enemy_structures:usize,pub enemy_strike_sites:usize,
    pub own_strike_sites:usize,pub enemy_houses:usize,
}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}
pub fn slot(t:&TypeFacts)->Option<Slot>{Some(match t.rules.kind.known()?{
    ObjectKind::Building=>Slot::Building,ObjectKind::Infantry=>Slot::Infantry,
    ObjectKind::Aircraft=>Slot::Aircraft,ObjectKind::Vehicle if *t.rules.naval.known()?=>Slot::Ship,
    ObjectKind::Vehicle=>Slot::Vehicle,
})}
pub fn health_permille(health:i32,strength:i32)->Option<u16>{
    if strength<=0||health<=0{return None;}
    Some((i64::from(health)*1000/i64::from(strength)).min(1000) as u16)
}
pub fn fight_points(strength:i32,hp:u16,armed:bool)->u32{
    if !armed{return 0;}
    (i64::from(strength.max(0))*i64::from(hp.min(1000))/1000) as u32
}
pub fn price_tier(cost:i32)->usize{if cost<=500{0}else if cost<=1000{1}else{2}}
fn inc(map:&mut BTreeMap<Role,usize>,role:Role){*map.entry(role).or_default()+=1;}
fn cell(w:&World,a:ActorId)->Option<Cell>{
    let u=w.actors.get(&a)?;u.position.known()?;
    let (x,y)=u.xy?;Some((u16::try_from(x).ok()?,u16::try_from(y).ok()?))
}
impl Census{
    /// excluded is the controller's actual occupied/specialist population.
    /// The complete ledger does not itself grant a lease.
    pub fn read(w:&World,f:&CensusFrame,excluded:&BTreeSet<ActorId>)->Option<Self>{
        if w.tick!=f.observed_at||!yes(&f.complete_own)||!yes(&f.complete_visible)||!yes(&f.complete_lines)
            ||f.own.len()>MAX_OWN||f.types.len()>MAX_TYPES||f.visible.len()>MAX_VISIBLE||f.lines.len()>MAX_LINES{return None;}
        // A native line is a single shared obligation. Unknown line occupancy
        // is not free; line and factory readiness are reported independently.
        for l in f.lines.values(){
            l.busy()?;
            for t in [l.product.known()?,l.ready.known()?].into_iter().flatten(){f.types.get(t)?;}
        }
        let mut out=Self{observed_at:w.tick,session:f.session,counts:[0;5],by_type:BTreeMap::new(),
            live:[Role::Generator,Role::Refinery,Role::Miner,Role::InfantryFactory,Role::VehicleFactory,
                Role::InfantryCombat,Role::GroundCombat].into_iter().map(|r|(r,0)).collect(),
            units:BTreeMap::new(),fighters:0,idle:0,limbo:0,handoffs:0,available_fighters:0,
            available_ground:0,available_points:0,tiers:[[0;3];5],able:[0;7],threat:[0;7],
            mobile_aa:BTreeSet::new(),yards:BTreeMap::new(),refinery_cells:BTreeMap::new(),
            repair_sites:BTreeMap::new(),yard_makers:0,anchor:None,enemy_structures:0,
            enemy_strike_sites:0,own_strike_sites:0,enemy_houses:*f.enemy_houses.known()?};
        let mut anchors=Vec::new();
        for (&a,u) in &f.own{
            if a.session!=f.session||f.visible.contains_key(&a){return None;}
            let t=f.types.get(&u.product)?;let s=slot(t)?;
            let hp=health_permille(*u.health.known()?,*t.strength.known()?)?;
            let combat=*roles::army(&t.rules).known()?;
            let ground=combat&&matches!(s,Slot::Infantry|Slot::Vehicle)&&!*t.airborne.known()?;
            let pts=if combat{fight_points(*t.strength.known()?,hp,*t.rules.armed.known()?)}else{0};
            let tier=if combat{let cost=*t.house_cost.known()?;if cost<0{return None;}price_tier(cost)}else{0};
            let orderable=*u.orderable.known()?;let hand=*u.hand_owned.known()?;
            let service=*u.in_service.known()?;
            let spawned=*t.rules.spawned.known()?;
            let maker=*t.rules.yard_maker.known()?;
            let miner=*t.rules.harvester.known()?||*t.rules.gatherer.known()?;
            out.counts[s.index()]+=1;*out.by_type.entry(u.product).or_default()+=1;
            if maker{out.yard_makers+=1;}
            let field=match u.presence{
                Presence::Field(p)=>{
                    // Native physical position, when supplied, must agree.
                    if w.actors.contains_key(&a)&&cell(w,a)!=Some(p){return None;}
                    Some(p)
                }
                Presence::FactoryHandoff{factory,cell:p}=>{
                    if a==factory||factory.session!=f.session||w.production.handoff_ready.contains(&a)
                        ||!f.own.get(&factory).is_some_and(|b|matches!(b.presence,Presence::Field(_))
                            &&f.types.get(&b.product).and_then(slot)==Some(Slot::Building))
                        ||w.actors.contains_key(&a)&&cell(w,a)!=Some(p){return None;}
                    if combat{out.handoffs+=1;}None
                }
                Presence::Limbo=>{if orderable||w.actors.get(&a).is_some_and(|b|b.position.known().is_some()){return None;}
                    if combat{out.limbo+=1;}None}
            };
            if let Some(p)=field{
                if s==Slot::Building{
                    if *t.rules.power.known()? >0{inc(&mut out.live,Role::Generator);}
                    if *t.rules.resource_destination.known()?{
                        inc(&mut out.live,Role::Refinery);out.refinery_cells.insert(a,p);
                    }
                    match t.rules.factory.known()?{
                        Some(FactoryKind::Infantry)=>inc(&mut out.live,Role::InfantryFactory),
                        Some(FactoryKind::Vehicle)=>inc(&mut out.live,Role::VehicleFactory),_=>{}
                    }
                    let yard=*t.yard.known()?;
                    if yard{out.yards.insert(a,p);}
                    anchors.push((if yard{if *t.foreign_yard.known()?{1}else{0}}else{2},a,p));
                    if *t.repair_bay.known()?{out.repair_sites.insert(a,p);}
                    if *t.strike_site.known()?{out.own_strike_sites+=1;}
                }else if miner{inc(&mut out.live,Role::Miner);}
                // Economic live stock counts physical conventional combatants,
                // even if currently manually steered. Availability is separate.
                if combat&&orderable{
                    if s==Slot::Infantry&&ground{inc(&mut out.live,Role::InfantryCombat);}
                    if s==Slot::Vehicle&&ground{inc(&mut out.live,Role::GroundCombat);}
                    out.fighters+=1;out.tiers[s.index()][tier]+=1;
                    if no(&u.busy)&&!service&&!hand&&!excluded.contains(&a){out.idle+=1;}
                    let weights=if yes(&t.gunner){u.active_weights.known()?}
                        else if no(&t.gunner){t.weights.known()?}else{return None;};
                    if weights.iter().any(|&v|v>1000){return None;}
                    for (i,&v) in weights.iter().enumerate(){if v>=ROLE_FLOOR{out.able[i]+=1;}}
                }
            }
            let available=field.is_some()&&combat&&orderable&&!hand&&!service&&!spawned&&!maker&&!miner&&pts>0
                &&!excluded.contains(&a)&&w.authority.permits(a,Domain::Forces)
                &&cell(w,a)==field&&w.actors.get(&a).and_then(|b|b.movement.known()).is_some_and(|m|m.contains(&Mode::Native));
            let main=available&&s!=Slot::Ship&&no(&t.irreplaceable);
            if available{
                out.available_fighters+=1;out.available_points+=u64::from(pts);
                if ground{out.available_ground+=1;}
                if ground&&hp>=500&&u.aa_output.known().is_some_and(|&v|v>=8){out.mobile_aa.insert(a);}
            }
            out.units.insert(a,Unit{product:u.product,slot:s,presence:u.presence,health_permille:hp,
                points:pts,tier,combat,ground,available,main_available:main});
        }
        out.anchor=anchors.into_iter().min().map(|(_,_,p)|p);
        let combat=CombatFrame::current(w);
        if combat.is_some_and(|c|c.targets.iter().any(|(id,t)|
            id.session==f.session&&matches!(t,TargetPresence::Hostile{..})&&!f.visible.contains_key(id))){return None;}
        for (&id,&product) in &f.visible{
            if id.session!=f.session||!matches!(combat.and_then(|c|c.targets.get(&id)),
                Some(TargetPresence::Hostile{health,..}) if !health.known().is_some_and(|&hp|hp<=0)){return None;}
            let t=f.types.get(&product)?;
            if slot(t)?==Slot::Building{
                out.enemy_structures+=1;if *t.strike_site.known()?{out.enemy_strike_sites+=1;}
            }else if !*t.rules.spawned.known()?{
                if let Some(i)=*t.counter.known()?{
                    if i>=7{return None;}out.threat[i]+=1;
                }
            }
        }
        Some(out)
    }
    pub fn home_points(&self,radius:i32)->u64{
        let Some(home)=self.anchor else{return 0;};
        self.units.values().filter(|u|u.available&&u.ground
            &&matches!(u.presence,Presence::Field(p) if cell_distance(home,p)<=radius))
            .map(|u|u64::from(u.points)).sum()
    }
    pub fn nearest_repair(&self,from:Cell)->Option<(ActorId,Cell)>{
        self.repair_sites.iter().map(|(&a,&p)|(a,p)).min_by_key(|(a,p)|{
            let dx=u64::from(p.0.abs_diff(from.0));let dy=u64::from(p.1.abs_diff(from.1));
            (dx*dx+dy*dy,*a)
        })
    }
    /// Visible lower-bound enemy strike tally only; zero visible sites is
    /// not proof the opponent lacks a hidden site.
    pub fn race_posture(&self)->bool{
        self.enemy_houses>0&&self.enemy_strike_sites>=self.enemy_houses
            &&self.own_strike_sites<self.yards.len().max(1)
    }
}
