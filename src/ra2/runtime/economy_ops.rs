//! M13 bounded economic observation. Wallet changes are NET cash only;
//! they never become an earned-income estimate or a spending authorization.
use super::{HostSnapshot,Order,Report,Runtime,Role,service::District};
use crate::{core::*,ra2::{CellKey,l0::mining::ore_rank}};
use std::collections::{BTreeMap,VecDeque};

const WINDOW:Tick=450;
const SAMPLE_GAP:Tick=45;
const STALL:Tick=300;
const COOLDOWN:Tick=450;

#[derive(Default)]
pub struct WalletTrend{samples:VecDeque<(Tick,i64)>}
impl WalletTrend{
    pub fn sample(&mut self,now:Tick,cash:i64){
        if cash<0{self.samples.clear();return;}
        if let Some(&(last,_))=self.samples.back(){
            if now==last{return;}
            if now<last||now-last>SAMPLE_GAP{self.samples.clear();}
        }
        self.samples.push_back((now,cash));
        while self.samples.front().is_some_and(|(at,_)|now.saturating_sub(*at)>WINDOW){
            self.samples.pop_front();
        }
        while self.samples.len()>64{self.samples.pop_front();}
    }
    fn span(&self,now:Tick)->Option<(Tick,i64,i64)>{
        let &(end,cash)=self.samples.back()?;
        let &(start,before)=self.samples.front()?;
        if now!=end||end.saturating_sub(start)<WINDOW/2{return None;}
        Some((end-start,before,cash))
    }
    pub fn net_delta(&self,now:Tick)->Option<i64>{
        let (_,before,cash)=self.span(now)?;
        Some(cash.saturating_sub(before))
    }
    /// Extra cushion only in an observed net drawdown, never adds predicted
    /// revenue to the wallet. Half-window buffer capped at 2,000 and 1/4 cash.
    pub fn cushion(&self,now:Tick)->i64{
        let Some((span,before,cash))=self.span(now)else{return 0;};
        let drop=before.saturating_sub(cash).max(0);
        drop.saturating_mul(225).checked_div(span as i64).unwrap_or(0).min(2000).min(cash/4)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MinerSample{pub id:ActorId,pub ty:i64,pub at:CellKey,pub stalled:bool}
#[derive(Clone,Debug,Default)]
pub struct Frame{
    pub at:Tick,
    /// Positive owned online periodic-cash rule capability, not earned money.
    pub alternate_income:bool,
    pub miners:Vec<MinerSample>,
}
#[derive(Clone,Copy)]
struct Stall{sample:MinerSample,since:Tick,last:Tick}
#[derive(Clone,Copy)]
struct Retry{task:TaskId,source:MinerSample,sent:Tick}
#[derive(Default)]
pub(super) struct State{
    pub wallet:WalletTrend,
    stalled:BTreeMap<ActorId,Stall>,
    retry:BTreeMap<ActorId,Tick>,
    pending:BTreeMap<ActorId,Retry>,
}
impl State{
    pub(super) fn observe_miners(&mut self,f:&HostSnapshot){
        let Some(frame)=f.aux_production.economy.as_ref().filter(|e|e.at==f.now)else{
            self.stalled.clear();return;
        };
        let old=std::mem::take(&mut self.stalled);
        for &s in &frame.miners{
            if !s.stalled||!f.own_handles.contains(&s.id.native)||!f.own_types.contains(&(s.id,s.ty)){continue;}
            let since=old.get(&s.id).filter(|p|p.sample==s&&f.now>=p.last&&f.now-p.last<=SAMPLE_GAP).map_or(f.now,|p|p.since);
            self.stalled.insert(s.id,Stall{sample:s,since,last:f.now});
        }
        self.retry.retain(|id,until| f.now<=*until&&f.own_types.iter().any(|(a,_)|a==id));
    }
}
impl Runtime{
    pub fn wallet_net_delta(&self,now:Tick)->Option<i64>{self.economy_ops.wallet.net_delta(now)}
    pub(super) fn cash_cushion(&self,f:&HostSnapshot)->i64{
        if !f.autonomous||self.strategy.recovery_spending(){0}else{
            let base=self.economy_ops.wallet.cushion(f.now);
            if self.conserve_extra_miner(f)&&self.wallet_net_delta(f.now).is_some_and(|d|d<0){
                base.max((f.cash.max(0)/8).min(1000))
            }else{base}
        }
    }
    pub fn stalled_miners(&self,now:Tick)->Vec<ActorId>{
        self.economy_ops.stalled.values().filter(|p|now>=p.last&&now-p.last<=SAMPLE_GAP
            &&now.saturating_sub(p.since)>=STALL&&self.economy_ops.retry.get(&p.sample.id).is_none_or(|t|now>=*t))
            .map(|p|p.sample.id).collect()
    }
    /// Reversible recovery only for continuous empty, motionless, off-ore
    /// native Harvest with no destination. Incomplete observations reset the
    /// timer; no loaded miner, no speculative path or hostile diversion.
    pub(super) fn recover_miner(&mut self,f:&HostSnapshot,d:&District,sink:&mut impl CommandSink<Order>)->Report{
        let Some(frame)=f.aux_production.economy.as_ref().filter(|e|e.at==f.now)else{return Report::Waiting;};
        let now=f.now;
        self.economy_ops.pending.retain(|id,p|{
            let sample=frame.miners.iter().find(|s|s.id==*id&&s.ty==p.source.ty);
            let progress=sample.is_some_and(|s|s.at!=p.source.at);
            if progress{self.l2.observe(p.task,Evidence::Satisfied,now);return false;}
            if !f.auth.permits(*id,Domain::Forces)||now.saturating_sub(p.sent)>=180{
                self.l2.cancel(p.task);return false;
            }
            true
        });
        for id in self.stalled_miners(now){
            if self.economy_ops.pending.contains_key(&id)||!f.auth.permits(id,Domain::Forces){continue;}
            let Some(s)=frame.miners.iter().find(|s|s.id==id&&s.stalled).copied()else{continue;};
            if !f.assets.iter().any(|a|a.id==id&&a.ty==s.ty&&a.role==Role::Truck&&a.cell==s.at){continue;}
            let Some((from,fields))=d.fields.get(&id)else{continue;};
            let Some(field)=fields.iter().filter(|p|p.cell!=s.at)
                .min_by_key(|p|ore_rank(*from,p.xy,p.haul,p.workers))else{continue;};
            let order=Order::RecoverHarvest{ty:s.ty,at:s.at,cell:field.cell};
            let Ok(task)=self.l2.assign(TaskSpec{actor:id,domain:Domain::Forces,goal:order,
                claims:vec![],deadline:now.saturating_add(180),no_progress_limit:180},&f.auth,now)else{continue;};
            let revision=self.l2.task(task).map_or(0,|t|t.revision);
            self.economy_ops.retry.insert(id,now.saturating_add(COOLDOWN));
            if self.submit_order(Proposal{task,revision,actor:id,domain:Domain::Forces,action:order},f,sink)==Submit::Submitted{
                self.economy_ops.pending.insert(id,Retry{task,source:s,sent:now});return Report::Submitted;
            }
            self.l2.cancel(task);
        }
        Report::Waiting
    }
}
