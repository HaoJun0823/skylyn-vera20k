//! Aircraft and naval purchasing share the existing service/Gateway path.
//! Positive sea memories are procurement evidence and M17 position-only patrol hints, never attack targets.
use super::{Asset,HostSnapshot,Line,Runtime,Role,Offer};
use super::reinforce::Product;
use crate::core::Tick;
use crate::ra2::{CellKey,l0::{naval_purchase as sea,plan_policy::BuildPlanItem as Item}};
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Contact {
    pub id:i64,
    pub ty:i64,
    pub cell:CellKey,
    pub xy:(u16,u16),
    pub hp:u64,
    pub seen:Tick,
    pub water_zone:Option<i64>,
    pub waterbeach_zone:Option<i64>,
}
#[derive(Clone,Copy,Debug)]
pub struct AirCandidate {
    pub ty:i64,pub cost:i64,pub owned:usize,
    pub airport_bound:bool,pub heavy:bool,pub signature:bool,
}
#[derive(Clone,Debug,Default)]
pub struct AirFrame {
    pub pads:usize,
    pub stock:usize,
    pub pool:usize,
    pub signatures:usize,
    pub heavy:usize,
    pub tiers:[usize;3],
    /// Native healthy loaded idle vs total observed fixed-wing work.
    pub idle_by_type:BTreeMap<i64,(usize,usize)>,
    pub candidates:Vec<AirCandidate>,
}
#[derive(Clone,Debug,Default)]
pub struct SeaFrame {
    pub targets:Vec<sea::Target>,
    pub hulls:Vec<sea::Hull>,
    pub candidates:Vec<sea::Candidate>,
}
#[derive(Clone,Copy,Debug)]
pub struct YardQuote {pub offer:Offer,pub site:CellKey}
#[derive(Clone,Debug,Default)]
pub struct Frame {
    pub contacts:Vec<Contact>,
    pub air:Option<AirFrame>,
    pub sea:Option<SeaFrame>,
    pub shipyard:Option<YardQuote>,
    pub operations:Option<super::mobility::Frame>,
    pub specialists:Option<super::specialist::Frame>,
    pub specialist_recruit:Option<super::specialist::Recruit>,
    pub expansion:Option<super::expansion::Quote>,
    pub initial_sites:Vec<super::InitialSite>,
    pub economy:Option<super::economy_ops::Frame>,
    pub maintenance:Option<super::maintenance::Frame>,
    pub ground_ops:Option<super::ground_ops::Frame>,
    pub expansion_recruit:Option<super::expansion::Recruit>,
    pub ability:Option<super::ability::Frame>,
    pub hospital:Option<super::hospital::Frame>,
    pub theater:Option<super::theater::Frame>,
    pub campaign:Option<super::campaign::Frame>,
    pub regional:Option<super::mobility::RegionalOre>,
    pub long_game:Option<super::long_game::Frame>,
}
#[derive(Default)]
pub(super) struct State {
    contacts:BTreeMap<i64,Contact>,
    idle_since:Option<Tick>,
    idle_types:BTreeMap<i64,Tick>,
    last_air:Option<Tick>,
    next_naval:Tick,
}
impl State {
    pub(super) fn observe(&mut self,f:&HostSnapshot){
        self.contacts.retain(|_,c|f.now>=c.seen && f.now-c.seen<=5400
            && !f.own_handles.contains(&c.id));
        for &c in &f.aux_production.contacts {
            if c.seen==f.now && c.hp>0 && !f.own_handles.contains(&c.id) {
                if !self.contacts.contains_key(&c.id){self.next_naval=f.now;}
                self.contacts.insert(c.id,c);
            }
        }
        if let Some(a)=&f.aux_production.air {
            if self.last_air.is_some_and(|t|f.now.saturating_sub(t)>60){
                self.idle_since=None;self.idle_types.clear();
            }
            self.last_air=Some(f.now);
            let (stock,idle)=a.idle_by_type.values().fold((0usize,0usize),|(s,i),(x,y)|(s.saturating_add(*x),i.saturating_add(*y)));
            if idle>0 && idle.saturating_mul(2)>=stock {self.idle_since.get_or_insert(f.now);}
            else {self.idle_since=None;}
            self.idle_types.retain(|ty,_|a.idle_by_type.get(ty)
                .is_some_and(|(s,i)|*i>0&&i.saturating_mul(2)>=*s));
            for (&ty,&(s,i)) in &a.idle_by_type {
                if i>0&&i.saturating_mul(2)>=s {self.idle_types.entry(ty).or_insert(f.now);}
            }
        }
    }
    fn air_due(&self,now:Tick)->bool{
        self.idle_since.is_none_or(|at|now.saturating_sub(at)<450)
    }
    fn type_due(&self,now:Tick,ty:i64)->bool{
        self.idle_types.get(&ty).is_none_or(|at|now.saturating_sub(*at)<450)
    }
}
impl Runtime {
    /// Read-only memory, expiry enforced even when the host skips a scan.
    pub fn sea_contacts(&self,now:Tick)->Vec<Contact>{
        self.aux_state.contacts.values().filter(|c|now>=c.seen&&now-c.seen<=5400).copied().collect()
    }
    fn aux_budget(&self,f:&HostSnapshot)->Option<i64>{
        let r=f.district.as_ref()?.roster.as_ref()?;
        let miner=r.reserve?;
        let free=f.cash.saturating_sub(self.committed()).saturating_sub(self.yard_hold).saturating_sub(miner).saturating_sub(self.cash_cushion(f));
        Some(free)
    }
    pub(super) fn side_priority(&self,f:&HostSnapshot)->Option<Product>{
        if !f.autonomous {return None;}
        if !self.aux_state.contacts.is_empty() && f.aux_production.sea.is_some(){return Some(Product::Naval);}
        let air=f.aux_production.air.as_ref()?;
        let r=f.district.as_ref()?.roster.as_ref()?;
        let vehicles=r.mobile.iter().filter(|x|x.2==Product::Armor).count();
        let free=self.aux_budget(f)?;
        let floor=r.choices.iter().filter(|c|c.kind==Product::Armor&&c.cost>0).map(|c|c.cost).min()?;
        if air.pads>0&&air.stock<air.pads.div_ceil(2)&&vehicles>=4
            &&self.aux_state.air_due(f.now)&&free>=2000&&free>=floor.saturating_mul(3)
            &&!self.strategy.recovering_income(){
            Some(Product::Aircraft)
        }else{None}
    }

    pub(super) fn choose_aux(&mut self,f:&HostSnapshot,kind:Product)->Option<(Asset,i64,i64)>{
        use crate::ra2::{composition::{airship_ratio_allows,signature_due},census::price_tier};
        if !f.autonomous || self.spending_quarantined(f)
            || self.gateway.pending(kind.scope()) || self.service.has_lane(kind.scope())
            || !self.service.retry_due(kind.scope(),f.now)
            || self.strategy.field_operation(){return None;}
        let d=f.district.as_ref()?;
        if d.line(f,kind)!=Line::Empty{return None;}
        let source=kind.producer(f)?;
        if self.l2.holder(&crate::core::Resource::Actor(source.id)).is_some(){return None;}
        let ready=|role|f.assets.iter().filter(|a|a.role==role&&a.ready).count();
        let refineries=ready(Role::Building(Item::Refinery));
        let miners=f.assets.iter().filter(|a|a.role==Role::Truck).count();
        if refineries==0||miners==0{return None;}
        let mut free=self.aux_budget(f)?;
        let r=d.roster.as_ref()?;
        if kind==Product::Naval{
            if f.now<self.aux_state.next_naval||self.sea_contacts(f.now).is_empty(){return None;}
            let sea=f.aux_production.sea.as_ref()?;
            self.aux_state.next_naval=f.now.saturating_add(30);
            let c=sea::choose(&sea.targets,&sea.hulls,&sea.candidates,free)?;
            return (c.producer==source.id.native).then_some((source,c.ty,c.cost));
        }
        if kind!=Product::Aircraft{return None;}
        let a=f.aux_production.air.as_ref()?;
        if self.strategy.recovering_income() || self.strategy.protecting_base(){return None;}
        // Preserve the native discretionary ground-floor branch. Income is
        // not available, so use the conservative funded-price alternative.
        if d.vehicle==Line::Empty && !self.service.has_lane(Product::Armor.scope()){
            let floor=r.choices.iter().filter(|c|c.kind==Product::Armor&&c.cost>0).map(|c|c.cost).min()?;
            free=free.saturating_sub(i64::from(crate::ra2::l0::finance::discretionary_floor(
                free.clamp(0,i32::MAX as i64) as i32,None,floor.clamp(0,i32::MAX as i64) as i32)));
        }
        if free<500{return None;}
        let ground=r.mobile.iter().filter(|x|x.2==Product::Armor).count();
        let possible=|x:&&AirCandidate| x.cost>0&&x.cost<=free
            &&(!x.airport_bound || a.stock<a.pads&&self.aux_state.type_due(f.now,x.ty))
            &&(!x.heavy || (refineries>=2&&miners>=2&&airship_ratio_allows(ground,a.heavy)));
        let mut candidates=a.candidates.iter().filter(possible).collect::<Vec<_>>();
        if free>=1500&&signature_due(true,a.pool,a.signatures){
            if let Some(c)=candidates.iter().copied().filter(|x|x.signature)
                .min_by_key(|x|(x.owned,std::cmp::Reverse(x.cost),x.ty)){
                return Some((source,c.ty,c.cost));
            }
        }
        // Exact Legacy fighter fallback: thinnest price band, least held,
        // dearest tie. Role/counter and native suggestions remain separate.
        candidates.sort_by_key(|c|{
            let band=price_tier(c.cost.clamp(0,i32::MAX as i64) as i32);
            (a.tiers[band],band,c.owned,std::cmp::Reverse(c.cost),c.ty)
        });
        candidates.first().map(|c|(source,c.ty,c.cost))
    }
}
