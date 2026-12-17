//! Explicit L1 integration of legacy expand.rs viability and the existing
//! ExpansionBank. No synthetic money, native build commands or hidden ore.
use crate::core::{ActorId,Domain,Fact,Tick};
use super::{census::{Census,CensusFrame,Slot,LineKind},economy::{EconomicFrame,Role,DeliveryKind},
    expansion::{self,EXPAND_MIN_CELLS,EXPAND_SCAN_CELLS,EXPAND_ORE_RING},
    l0::{expansion_policy as p,finance::{Budget,projected_power_shortfall},site_risk::{Cell,cell_distance}},
    production::{ProductType,DecisionId,ProductionDecision,FactoryChoice},world::{World,CellKey}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_MAKERS:usize=64;
pub const MAX_SITES:usize=512;
pub const MAX_ORE:usize=16384;
#[derive(Clone,Debug)]
pub struct ProspectivePost{
    pub producer:ActorId,pub cell:CellKey,pub xy:Cell,
    pub selectable:Fact<bool>,pub reachable:Fact<bool>,pub deployable:Fact<bool>,pub sustainable:Fact<bool>,pub safe_leg:Fact<bool>,
}
#[derive(Clone,Debug)]
pub struct MakerOffer{
    /// Native class-list order, positive rule relation to the owned yard type.
    pub product:ProductType,pub yard:ProductType,pub class_legal:Fact<bool>,
    pub posts:Vec<ProspectivePost>,
    /// In native prerequisite order, only genuine missing prerequisite
    /// candidates interpreted by the host. Actual absence is checked below.
    pub prerequisites:Vec<ProductType>,
}
#[derive(Clone,Debug)]
pub struct FundingFrame{
    pub observed_at:Tick,pub session:u64,
    pub emergency_spending:Fact<bool>,pub under_attack:Fact<bool>,
    pub recovering_income:Fact<bool>,pub recovering_under_fire:Fact<bool>,
    pub mobilizing:Fact<bool>,pub power_blackout:Fact<bool>,
    pub local_air_emergency:Fact<bool>,pub director_allows:Fact<bool>,
    pub quality_reserve:Fact<i32>,pub required_home_points:Fact<u32>,
    pub pending_native_production:Fact<bool>,
    /// Last-seen ore stages; positive current legal strategic safety is
    /// required for the expansion seam. No hidden live overlay read.
    pub ore:BTreeMap<Cell,(u8,Fact<bool>)>,
    pub makers:Vec<MakerOffer>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum FundingReview{
    Unknown,Declined,ExistingCommitment,AlreadyReviewed,
    Saving{product:ProductType,required_cash:i32,reserve:i32},
    Proposed{decision:ProductionDecision,site:Option<CellKey>},
}
#[derive(Default)]
pub(crate) struct Funding{
    bank:p::ExpansionBank,scope:Option<(u64,u64)>,
    last:Option<Tick>,hold:Option<(u64,Tick,i32)>,
}
fn yes(f:&Fact<bool>)->bool{f.known()==Some(&true)}
fn no(f:&Fact<bool>)->bool{f.known()==Some(&false)}
impl Funding{
    pub(crate) fn reserve(&self,w:&World)->i32{
        self.hold.filter(|(epoch,at,_)|*epoch==w.authority.epoch&&*at==w.tick).map_or(0,|(_,_,h)|h)
    }
    pub(crate) fn reset(&mut self){*self=Self::default();}
    pub(crate) fn begin(&mut self,w:&World,session:u64)->bool{
        let scope=(session,w.authority.epoch);
        if self.scope!=Some(scope)||self.last.is_some_and(|at|w.tick<at){self.reset();self.scope=Some(scope);}
        if self.last==Some(w.tick){return false;}
        self.last=Some(w.tick);self.hold=None;true
    }
    pub(crate) fn interrupt(&mut self,now:Tick){self.bank.interrupt(now);self.hold=None;}
    pub(crate) fn allocated(&mut self){self.bank.clear();self.hold=None;}
    pub(crate) fn review(&mut self,w:&World,f:&FundingFrame,raw:&CensusFrame,c:&Census,
        budget:Budget,id:DecisionId,deadline:Tick,excluded:&BTreeSet<ActorId>)->FundingReview{
        let result=self.evaluate(w,f,raw,c,budget,id,deadline,excluded);
        if matches!(&result,FundingReview::Unknown|FundingReview::Declined){self.interrupt(w.tick);}
        result
    }
    fn evaluate(&mut self,w:&World,f:&FundingFrame,raw:&CensusFrame,c:&Census,
        budget:Budget,id:DecisionId,deadline:Tick,excluded:&BTreeSet<ActorId>)->FundingReview{
        if f.observed_at!=w.tick||c.observed_at!=w.tick||f.session!=c.session||raw.session!=f.session
            ||f.makers.len()>MAX_MAKERS||f.ore.len()>MAX_ORE||f.makers.iter().any(|m|m.posts.len()>MAX_SITES||m.prerequisites.len()>MAX_MAKERS)
            ||id.0==0||deadline<=w.tick{return FundingReview::Unknown;}
        let adverse=[&f.emergency_spending,&f.under_attack,&f.recovering_income,&f.recovering_under_fire,
            &f.mobilizing,&f.power_blackout,&f.local_air_emergency,&f.pending_native_production];
        if adverse.iter().any(|x|yes(x)){return FundingReview::Declined;}
        if adverse.iter().any(|x|!no(x))||f.director_allows.known().is_none(){return FundingReview::Unknown;}
        let Some(&quality)=f.quality_reserve.known()else{return FundingReview::Unknown;};
        let Some(&required)=f.required_home_points.known()else{return FundingReview::Unknown;};
        if quality<0{return FundingReview::Unknown;}
        let Some(e)=EconomicFrame::current(w)else{return FundingReview::Unknown;};
        let Some(finance)=w.production.finance.as_ref().filter(|x|x.observed_at==w.tick)else{return FundingReview::Unknown;};
        let Some(&(output,drain))=e.planned_power.known()else{return FundingReview::Unknown;};
        let Some(&wallet)=finance.wallet.known()else{return FundingReview::Unknown;};
        if output<0||drain<0||wallet<0{return FundingReview::Unknown;}
        let live=|r|c.live.get(&r).copied().unwrap_or(0);
        if quality>0||output<drain||c.yards.is_empty()||c.yard_makers>0
            ||live(Role::Generator)==0||live(Role::InfantryFactory)==0||live(Role::VehicleFactory)==0
            ||live(Role::Refinery)==0||live(Role::Miner)==0||c.home_points(20)<u64::from(required){
            return FundingReview::Declined;
        }
        // Unknown queue tails cannot prove that a maker is not already ordered.
        if raw.lines.values().any(|l|l.kind==LineKind::Vehicle&&l.queued.known()!=Some(&0)
            ||[l.product.known(),l.ready.known()].into_iter().flatten().flatten().any(|ty|
                raw.types.get(ty).is_none_or(|t|!no(&t.rules.yard_maker)))){
            return FundingReview::Declined;
        }
        let Some(home)=c.anchor else{return FundingReview::Unknown;};
        let bases:Vec<_>=c.yards.values().copied().collect();
        let safe_ore:BTreeMap<_,_>=f.ore.iter().filter(|(p,(_,safe))|yes(safe)
            &&bases.iter().all(|&at|cell_distance(**p,at)>22)
            &&c.refinery_cells.values().all(|&at|cell_distance(**p,at)>16))
            .map(|(&p,(stage,_))|(p,*stage)).collect();
        let stock=safe_ore.values().map(|&stage|u32::from(stage)+1).sum::<u32>();
        if stock==0{return FundingReview::Declined;}
        let Some(aim)=expansion::expansion_aim(&safe_ore,home,&bases)else{return FundingReview::Declined;};
        // Resolve the maker's actual deploy target and native yard ownership.
        // Prospective exit must belong to an actual owned eligible producer.
        let valid_post=|m:&MakerOffer,post:&ProspectivePost|{
            post.producer.session==c.session&&!excluded.contains(&post.producer)
                &&raw.own.get(&post.producer).is_some_and(|u|no(&u.hand_owned)&&no(&u.in_service)&&yes(&u.orderable))
                &&c.units.get(&post.producer).is_some_and(|u|u.slot==Slot::Building
                &&matches!(u.presence,super::census::Presence::Field(_)))
                &&w.production.factories.get(&post.producer).is_some_and(|fac|yes(&fac.ready)
                    &&raw.lines.get(&fac.line).is_some_and(|l|l.kind==LineKind::Vehicle&&l.busy().is_some()))
                &&w.authority.permits(post.producer,Domain::Production)&&post.xy!=home
                &&bases.iter().all(|&b|cell_distance(b,post.xy)>=EXPAND_MIN_CELLS)
                &&cell_distance(home,post.xy)<=EXPAND_SCAN_CELLS&&cell_distance(aim,post.xy)<=EXPAND_ORE_RING
                &&yes(&post.selectable)&&yes(&post.reachable)&&yes(&post.deployable)&&yes(&post.sustainable)&&yes(&post.safe_leg)
                &&m.product!=m.yard
        };
        let offers:Vec<_>=f.makers.iter().filter_map(|m|{
            let t=raw.types.get(&m.product)?;let yard=raw.types.get(&m.yard)?;
            if !yes(&m.class_legal)||super::census::slot(t)!=Some(Slot::Vehicle)
                ||!yes(&t.rules.yard_maker)||t.deploys_into.known()!=Some(&Some(m.yard))
                ||!yes(&yard.yard)||super::census::slot(yard)!=Some(Slot::Building)
                ||!c.yards.keys().any(|a|c.units.get(a).is_some_and(|u|u.product==m.yard)){return None;}
            let price=finance.cost(m.product).filter(|&n|n>0)?;
            let offer=e.products.get(&m.product)?;
            let power=*offer.power.known()?;
            if offer.kind!=DeliveryKind::Unit||!yes(&offer.delivery_supported)
                ||power<0&&projected_power_shortfall(output,drain.saturating_add(power.saturating_neg())){return None;}
            let posts:Vec<_>=m.posts.iter().filter(|p|valid_post(m,p)).collect();
            if posts.is_empty(){return None;}
            Some((m,price,posts))
        }).collect();
        if offers.is_empty(){return FundingReview::Declined;}
        let expansion_price=p::expansion_price(offers.iter().map(|(_,price,_)|*price).min());
        if !p::expansion_is_worth_saving_for(p::ExpansionWorthFacts{
            yard_stands:true,initialized:true,director_allows_expansion:yes(&f.director_allows),
            income_rate:e.income_per_minute.known().copied(),credits:wallet,expansion_price,
            refineries:live(Role::Refinery),harvesters:live(Role::Miner),
            home_defense_points:c.home_points(20).min(i32::MAX as u64) as i32,
            required_front_points:u64::from(required).min(i32::MAX as u64) as i32,
            safe_expansion_ore_stock:stock,yard_type_available:true,..Default::default()
        }){return FundingReview::Declined;}
        // First legal actually buildable maker in class order. Busy line may
        // justify saving, not queueing duplicate work or changing its primary.
        let mut selected=None;
        for (m,price,posts) in &offers{
            let pending=raw.lines.values().any(|l|l.product.known()==Some(&Some(m.product))
                ||l.ready.known()==Some(&Some(m.product)));
            if pending{return FundingReview::Declined;}
            let mut known:Vec<_>=posts.iter().copied().filter_map(|post|{
                let fac=w.production.factories.get(&post.producer)?;
                if !fac.buildable.contains(&m.product){return None;}
                let busy=raw.lines.get(&fac.line)?.busy()?;
                let idle=*fac.idle.known()?;
                if idle==busy{return None;}
                Some((post,busy))
            }).collect();
            known.sort_by_key(|(post,busy)|(*busy,cell_distance(aim,post.xy),post.producer,post.cell));
            if let Some((post,busy))=known.first().copied(){
                selected=Some((*m,*price,post,busy));break;
            }
        }
        if selected.is_none()&&offers.iter().any(|(m,_,posts)|posts.iter().any(|post|
            w.production.factories.get(&post.producer).is_some_and(|fac|fac.buildable.contains(&m.product)))){
            return FundingReview::Unknown;
        }
        let context=p::SecondBaseContext{now:w.tick,owns_power:true,owns_barracks:true,owns_weapons_factory:true,
            expansion_worth_saving_for:true,map_extent_known:true,reachable_expansion_site:true,
            free_after_commitment:budget.free,income_rate:e.income_per_minute.known().copied(),expansion_price,
            building_queue_busy:raw.lines.values().any(|l|l.kind==LineKind::Building&&l.busy()!=Some(false)),
            vehicle_queue_busy:selected.is_some_and(|(_,_,_,busy)|busy),..Default::default()};
        let candidate=selected.map(|(m,price,_,_)|p::YardMakerCandidate{type_id:m.product,price,in_production:false});
        let mut support=None;
        let mut support_factory=None;
        if candidate.is_none()&&!context.building_queue_busy
            &&raw.lines.values().filter(|l|l.kind==LineKind::Building).all(|l|l.queued.known()==Some(&0)){
            'outer: for (m,_,_) in &offers{
                for &ty in &m.prerequisites{
                    if c.by_type.get(&ty).copied().unwrap_or(0)>0||raw.lines.values().any(|l|
                        l.product.known()==Some(&Some(ty))||l.ready.known()==Some(&Some(ty))){continue;}
                    let Some(offer)=e.products.get(&ty)else{continue;};
                    let Some(price)=finance.cost(ty).filter(|&n|n>0&&n<=budget.free)else{continue;};
                    let Some(&power)=offer.power.known()else{continue;};
                    if offer.kind!=DeliveryKind::PlacedStructure||!yes(&offer.delivery_supported)
                        ||raw.types.get(&ty).and_then(super::census::slot)!=Some(Slot::Building)
                        ||power<0&&projected_power_shortfall(output,drain.saturating_add(power.saturating_neg())){continue;}
                    let producer=w.production.factories.iter().find_map(|(&a,fac)|
                        (a.session==c.session&&!excluded.contains(&a)
                            &&raw.own.get(&a).is_some_and(|u|no(&u.hand_owned)&&no(&u.in_service)&&yes(&u.orderable))
                            &&c.units.get(&a).is_some_and(|u|u.slot==Slot::Building&&matches!(u.presence,super::census::Presence::Field(_)))
                            &&w.authority.permits(a,Domain::Production)&&yes(&fac.ready)&&yes(&fac.idle)
                            &&fac.buildable.contains(&ty)&&raw.lines.get(&fac.line).is_some_and(|l|l.kind==LineKind::Building&&l.busy()==Some(false))).then_some(a));
                    if let Some(a)=producer{
                        support=Some(p::YardMakerSupportCandidate{type_id:ty,price,native_legal:true,producer_available:true,power_deficit:false});
                        support_factory=Some(a);break 'outer;
                    }
                }
            }
        }
        match p::invest_second_base(&mut self.bank,context,candidate,support){
            p::SecondBaseAction::Declined=>FundingReview::Declined,
            p::SecondBaseAction::SaveForMaker{type_id,required_cash,reserve}=>{
                self.hold=Some((w.authority.epoch,w.tick,reserve));
                FundingReview::Saving{product:type_id,required_cash,reserve}
            }
            p::SecondBaseAction::PurchaseMaker{type_id,price,required_cash}=>{
                let Some((_,_,post,false))=selected else{return FundingReview::Unknown;};
                let hold=required_cash.max(expansion_price).saturating_sub(price);
                if budget.free<price.saturating_add(hold){return FundingReview::Declined;}
                FundingReview::Proposed{decision:ProductionDecision{id,product:type_id,quantity:1,priority:35,
                    max_unit_cost:Some(price),reserve_credits:hold,factory:FactoryChoice::Fixed(post.producer),
                    allow_resume:false,deadline,no_progress_limit:600},site:Some(post.cell)}
            }
            p::SecondBaseAction::BuildMakerPrerequisite{type_id}=>{
                let Some(a)=support_factory else{return FundingReview::Unknown;};
                let Some(price)=finance.cost(type_id)else{return FundingReview::Unknown;};
                FundingReview::Proposed{decision:ProductionDecision{id,product:type_id,quantity:1,priority:35,
                    max_unit_cost:Some(price),reserve_credits:0,factory:FactoryChoice::Fixed(a),
                    allow_resume:false,deadline,no_progress_limit:600},site:None}
            }
        }
    }
}
