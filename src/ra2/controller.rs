use super::{
    actor::{ActorBank, observe_goal},
    guard, l0,
    l4::Executor,
    world::*,
    production::{DecisionId, OrderError, ProductionBook, ProductionDecision, ProductionOrder},
    team::{Team, TeamBook, TeamError, TeamId},
};
use crate::core::*;
use std::collections::{BTreeMap, BTreeSet};

/// L1 intent: goal and optional eligible population, never a forced route.
/// The probe's intent comes from the player; a native strategy or LLM can
/// later produce the same typed objective.
#[derive(Clone, Debug)]
pub struct Intent {
    pub goal: Goal,
    pub candidates: Vec<ActorId>,
    pub deadline: Tick,
    pub no_progress_limit: Tick,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    NoCandidate,
    Assign(AssignError),
}

/// Explicit L1 ordinary objective and allowed membership. The rally is a
/// physical assembly witness, not a destination synthesized by L0.
#[derive(Clone, Debug)]
pub struct OrdinaryRequest {
    pub target: ActorId,
    pub rally: l0::site_risk::Cell,
    pub candidates: BTreeSet<ActorId>,
    pub minimum: usize,
    pub deadline: Tick,
    pub no_progress_limit: Tick,
}
#[derive(Clone, Debug)]
pub struct OrdinaryFront {
    pub id: TaskId,
    pub target: ActorId,
    pub target_cell: l0::site_risk::Cell,
    pub minimum: usize,
    pub assignments: BTreeMap<ActorId, TaskId>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrdinaryPlanError {
    Review(l0::ordinary_policy::ReviewError),
    ExistingFront,
    WorkLimit,
    Assign(AssignError),
}
const MAX_ORDINARY_FRONTS: usize = 64;

pub struct Controller {
    pub l2: Coordinator<Goal>,
    pub actors: ActorBank,
    gateway: Gateway<Action>,
    executor: Executor,
    production: ProductionBook,
    teams: TeamBook,
    transport_pairs: Vec<(TaskId,TaskId)>,
    transit: super::transport::TransitBook,
    captures: super::capture::CaptureBook,
    recoveries: BTreeMap<ActorId,super::recovery::Recovery>,
    deployments: BTreeMap<ActorId,(TaskId,super::expansion::Deployment)>,
    blocked_expansion_sites: BTreeMap<(u16,u16),Tick>,
    maker_risk_retry: BTreeMap<ActorId,Tick>,
    yard_commitments: super::expansion::YardCommitments,
    abilities: super::ability::AbilityBook,
    chronos: super::chrono_ops::Book,
    lifecycle: super::lifecycle::Lifecycle,
    expansion_funding: super::expansion_funding::Funding,
    regional_director: super::regional::Director,
    investment: super::investment::InvestmentSurvey,
    service_investment: super::investment::ServiceSurvey,
    maritime: l0::naval::MaritimeMemory,
    maritime_searches: BTreeMap<TaskId,l0::naval::Cell>,
    ordinary_fronts: BTreeMap<TaskId, OrdinaryFront>,
    asset_capture_tasks: BTreeSet<TaskId>,
    joint_captures: BTreeMap<TaskId, super::joint::JointCapture>,
    combat_marches: BTreeSet<TaskId>,
    micro_required_tasks: BTreeSet<TaskId>,
    native_required_tasks: BTreeSet<TaskId>,
    special_tasks: BTreeSet<TaskId>,
    raid_ops: BTreeMap<TaskId,super::raid::RaidOperation>,
    shield_ops: BTreeMap<TaskId,super::shield_ops::Operation>,
    remote_recovery: BTreeMap<ActorId, l0::asset_recovery_policy::RecoveryAdvice>,
    last_tick: Option<Tick>,
    last_economic_review: Option<(u64,Tick)>,
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            l2: Coordinator::default(),
            actors: ActorBank::default(),
            gateway: Gateway::new(15),
            executor: Executor::default(),
            production: ProductionBook::default(),
            teams: TeamBook::default(),
            transport_pairs: Vec::new(),
            transit: super::transport::TransitBook::default(),
            captures: super::capture::CaptureBook::default(),
            recoveries: BTreeMap::new(),
            deployments: BTreeMap::new(),
            blocked_expansion_sites: BTreeMap::new(),
            maker_risk_retry: BTreeMap::new(),
            yard_commitments: Default::default(),
            abilities: Default::default(),
            chronos: Default::default(),
            lifecycle: Default::default(),
            expansion_funding: Default::default(),
            regional_director: Default::default(),
            investment: Default::default(),
            service_investment: Default::default(),
            maritime: Default::default(),
            maritime_searches: BTreeMap::new(),
            ordinary_fronts: BTreeMap::new(),
            asset_capture_tasks: BTreeSet::new(),
            joint_captures: BTreeMap::new(),
            combat_marches: BTreeSet::new(),
            micro_required_tasks: BTreeSet::new(),
            native_required_tasks: BTreeSet::new(),
            special_tasks: BTreeSet::new(),
            raid_ops: BTreeMap::new(),
            shield_ops: BTreeMap::new(),
            remote_recovery: BTreeMap::new(),
            last_tick: None,
            last_economic_review: None,
        }
    }
}
impl Controller {
    /// L2 chooses a feasible reservation from L0's ranked population.
    /// A domain plan may instead reserve multiple independent actors in one
    /// `assign_batch`; it must never create a synthetic composite actor.
    /// Explicit L1 query of an exact candidate assault cohort. L0 reviews
    /// current combat facts; L2 rejects members committed to other work.
    /// No assignment, cancellation, or special risk exception is created.
    pub fn assault_advice(&self, world: &World,
        projection: &l0::assault_policy::AssaultProjection,
        mode: l0::assault_policy::AssaultMode)
        -> Result<l0::assault_policy::Forecast, l0::assault_policy::ForecastError>
    {
        use l0::assault_policy::ForecastError;
        let evaluated = l0::assault_policy::forecast(world, projection, mode, false)?;
        for member in &projection.members {
            let actor = member.actor;
            if self.ability_reserved(actor) || self.recovery_reserved(actor)
                || self.captures.reserved(actor) || self.transit.reserved(actor)
                || self.teams.owner(actor).is_some() || self.production.pending_on(actor)
                || guard::has_non_guard_lease(&self.l2, actor)
                || (self.production.is_delivered(actor)
                    && !world.production.handoff_ready.contains(&actor)) {
                return Err(ForecastError::Ineligible);
            }
        }
        Ok(evaluated)
    }
    fn remember_micro(&mut self,w:&World,ids:&[TaskId]){
        for &id in ids{
            if self.l2.task(id).is_some_and(|t|t.spec.domain==Domain::Forces&&w.native_orders.contains_key(&t.spec.actor)){
                self.native_required_tasks.insert(id);
            }
            if self.l2.task(id).is_some_and(|t|w.micro.contains_key(&t.spec.actor)
                &&matches!(&t.spec.goal,Goal::Attack{..}|Goal::Guard{..}|Goal::Escort{..}|Goal::Screen{..})){
                self.micro_required_tasks.insert(id);
            }
        }
    }
    fn ability_reserved(&self,a:ActorId)->bool{self.abilities.reserved(a)||self.chronos.reserved(a)}
    fn ordinary_available(&self, world: &World, actor: ActorId) -> bool {
        !self.chronos.reserved(actor)&&self.ordinary_available_without_chrono(world,actor)
    }
    fn ordinary_available_without_chrono(&self,world:&World,actor:ActorId)->bool{
        self.lifecycle.planning_allowed(world,actor)&&!self.abilities.reserved(actor) && !self.recovery_reserved(actor)
            && !self.captures.reserved(actor) && !self.transit.reserved(actor)
            && self.teams.owner(actor).is_none() && !self.production.pending_on(actor)
            && (!self.production.is_delivered(actor) || world.production.handoff_ready.contains(&actor))
            && !super::mining::service_blocked(world, actor)
            && !super::transport::service_blocked(world, actor)
    }
    fn ordinary_target_reserved(&self, target: ActorId) -> bool {
        let key = Resource::Shared(format!("ra2:capture:{}:{}:{}",target.session,target.native,target.incarnation));
        self.recovery_reserved(target) || self.captures.reserved(target) || self.l2.holder(&key).is_some()
    }
    fn prune_ordinary(&mut self) {
        let l2 = &self.l2;
        self.ordinary_fronts.retain(|_, f| f.assignments.values().any(|id|
            l2.task(*id).is_some_and(|t| !t.state.terminal())));
    }
    pub fn ordinary_front(&self, id: TaskId) -> Option<&OrdinaryFront> {
        self.ordinary_fronts.get(&id)
    }
    /// Launch only an assembled, rule-admitted ordinary front on an
    /// explicitly requested target. All independent tasks are reserved in
    /// ONE Coordinator transaction. Only default guards may be replaced.
    pub fn plan_ordinary_front(&mut self, world: &World, request: OrdinaryRequest)
        -> Result<TaskId, OrdinaryPlanError>
    {
        use l0::ordinary_policy as policy;
        self.prune_ordinary();
        if self.ordinary_fronts.len() >= MAX_ORDINARY_FRONTS
            || request.candidates.len() > policy::MAX_ACTORS { return Err(OrdinaryPlanError::WorkLimit); }
        if self.ordinary_target_reserved(request.target) {
            return Err(OrdinaryPlanError::Review(policy::ReviewError::Ineligible));
        }
        let population: BTreeSet<_> = request.candidates.iter().copied().filter(|&actor|
            self.ordinary_available(world, actor) && !guard::has_non_guard_lease(&self.l2, actor)
                && !self.ordinary_fronts.values().any(|f| f.assignments.get(&actor)
                    .and_then(|id| self.l2.task(*id)).is_some_and(|t| !t.state.terminal())))
            .collect();
        let advice = policy::assembled_front(world, request.target, request.rally,
            &population, request.minimum).map_err(OrdinaryPlanError::Review)?;
        let combat = super::combat::CombatFrame::current(world);
        if self.ordinary_fronts.values().any(|f| {
            let current_cell = combat.and_then(|c| c.hostile_xy(f.target))
                .and_then(|(x,y)| u16::try_from(x).ok().zip(u16::try_from(y).ok()))
                .unwrap_or(f.target_cell);
            f.target.session == advice.target.session && (f.target == advice.target
                || l0::site_risk::cell_distance(current_cell, advice.target_cell) <= policy::FRONT_SEPARATION)
        }) { return Err(OrdinaryPlanError::ExistingFront); }
        let mut specs = Vec::with_capacity(advice.members.len());
        let mut replace = BTreeSet::new();
        for &actor in &advice.members {
            replace.extend(guard::replacement(&self.l2, actor));
            specs.push(TaskSpec { actor, domain: Domain::Forces,
                goal: Goal::Attack { target: advice.target, risk: super::combat::Risk::Cautious },
                claims: vec![], deadline: request.deadline,
                no_progress_limit: request.no_progress_limit.min(policy::STALL) });
        }
        let ids = self.l2.assign_replacing(specs, &replace, &world.authority, world.tick)
            .map_err(OrdinaryPlanError::Assign)?;
        self.remember_micro(world,&ids);
        let id = ids[0]; // advice requires positive points and at least one member
        self.ordinary_fronts.insert(id, OrdinaryFront { id, target: advice.target,
            target_cell: advice.target_cell, minimum: advice.minimum,
            assignments: advice.members.into_iter().zip(ids).collect() });
        Ok(id)
    }
    /// Explicit release of this objective, including its paused tasks.
    /// Already submitted native actions cannot be retroactively undone.
    pub fn cancel_ordinary_front(&mut self, id: TaskId) {
        self.regional_director.cancel_front(id);
        if let Some(front) = self.ordinary_fronts.remove(&id) {
            for task in front.assignments.values() { self.l2.cancel(*task); }
        }
    }
    fn admitted_ordinary(&self, world: &World, front: &OrdinaryFront) -> BTreeSet<TaskId> {
        if self.ordinary_target_reserved(front.target) { return BTreeSet::new(); }
        let live: BTreeSet<_> = front.assignments.iter().filter(|entry|
            self.ordinary_available(world, *entry.0)
                && self.l2.permits(*entry.1, *entry.0, Domain::Forces, &world.authority, world.tick)
                &&self.l2.task(*entry.1).is_some_and(|t|super::micro::permits_attack(world,*entry.0,front.target,false,
                    self.micro_required_tasks.contains(entry.1)||self.actors.requires_micro(t)).is_ok()))
            .map(|(&actor, _)| actor).collect();
        let actors = l0::ordinary_policy::review_front(world, front.target, front.minimum, &live)
            .unwrap_or_default();
        actors.iter().filter_map(|a| front.assignments.get(a).copied()).collect()
    }
    /// Observe every ordinary task before admitting any ordinary proposal.
    /// This makes a same-update pause/revocation visible to the remaining
    /// cohort instead of counting its departed member for one more command.
    fn review_ordinary(&mut self, world: &World) -> (BTreeSet<TaskId>, BTreeSet<TaskId>) {
        self.prune_ordinary();
        if let Some(combat)=super::combat::CombatFrame::current(world) {
            for front in self.ordinary_fronts.values_mut() {
                if let Some(cell)=combat.hostile_xy(front.target)
                    .and_then(|(x,y)|u16::try_from(x).ok().zip(u16::try_from(y).ok())) {
                    front.target_cell=cell;
                }
            }
        }
        let mut managed = BTreeSet::new();
        let fronts: Vec<_> = self.ordinary_fronts.values().cloned().collect();
        for front in &fronts {
            let admitted = self.admitted_ordinary(world, front);
            for &id in front.assignments.values() {
                managed.insert(id);
                let Some(task) = self.l2.task(id).filter(|t| t.state.active()).cloned() else { continue; };
                let mut evidence = observe_goal(&task, world);
                if !matches!(evidence, Evidence::Satisfied | Evidence::Impossible) {
                    if !admitted.contains(&id) { evidence = Evidence::Unknown; }
                    else if evidence == Evidence::Pending && self.actors.observed_progress_scoped(&task,world,self.micro_required_tasks.contains(&id)) {
                        evidence = Evidence::Progress;
                    }
                }
                self.l2.observe_revision(id, task.revision, evidence, world.tick);
            }
        }
        // Now all task states have changed, recompute before submitting.
        let mut allowed = BTreeSet::new();
        for front in &fronts { allowed.extend(self.admitted_ordinary(world, front)); }
        for id in managed.difference(&allowed) {
            self.l2.blocked(*id);
        }
        (managed, allowed)
    }
    /// L1 names a strategic asset; L2 uses its existing exclusive Capture
    /// lease and CaptureBook receipts. No new capture or ownership ledger.
    pub fn plan_asset_capture(&mut self, world: &World, target: ActorId,
        candidates: Vec<ActorId>, deadline: Tick, no_progress_limit: Tick)
        -> Result<TaskId, PlanError>
    {
        if candidates.len() > l0::ordinary_policy::MAX_ACTORS { return Err(PlanError::NoCandidate); }
        let candidates = candidates.into_iter().filter(|&actor|
            l0::asset_policy::admitted(world, actor, target)).collect();
        let id = self.plan(Intent { goal: Goal::Capture { target }, candidates,
            deadline, no_progress_limit }, world)?;
        self.asset_capture_tasks.insert(id);
        Ok(id)
    }
    /// Reserve an exact engineer and all support roles in ONE L2 transaction.
    /// A failed precondition cannot replace even a default guard.
    pub fn plan_joint_capture(&mut self, w:&World, r:super::joint::JointRequest)
        ->Result<TaskId,PlanError>
    {
        use super::joint::{self,Access,Stage};
        if self.joint_captures.len()>=joint::MAX_OPERATIONS || r.screens.is_empty()
            || r.screens.len()>joint::MAX_SCREENS || self.ordinary_target_reserved(r.target)
            || self.joint_captures.values().any(|j|j.target==r.target) {
            return Err(PlanError::NoCandidate);
        }
        match (joint::access(w,r.engineer,r.target),r.breaker) {
            (Access::Open,None)|(Access::Blocked,Some(_))=>{},
            _=>return Err(PlanError::NoCandidate),
        }
        let mut roles:Vec<_>=r.screens.iter().map(|&a|(a,Goal::Screen{target:r.target})).collect();
        if let Some(a)=r.breaker {roles.push((a,Goal::Breach{target:r.target}));}
        roles.push((r.engineer,Goal::Capture{target:r.target}));
        let mut seen=BTreeSet::new();let mut replace=BTreeSet::new();let mut specs=Vec::new();
        for (actor,goal) in roles {
            if actor==r.target || actor.session!=r.target.session || !seen.insert(actor)
                || !self.ordinary_available(w,actor) || guard::has_non_guard_lease(&self.l2,actor)
                || l0::task_candidates(w,&goal,&[actor]).is_empty()
                || self.joint_captures.values().any(|j|j.tasks().any(|id|self.l2.task(id)
                    .is_some_and(|t|t.spec.actor==actor&&!t.state.terminal()))) {
                return Err(PlanError::NoCandidate);
            }
            replace.extend(guard::replacement(&self.l2,actor));
            let claims=match &goal{
                Goal::Capture{target}=>vec![Resource::Shared(format!("ra2:capture:{}:{}:{}",target.session,target.native,target.incarnation))],
                Goal::Breach{target}=>vec![Resource::Shared(format!("ra2:breach:{}:{}:{}",target.session,target.native,target.incarnation))],
                _=>vec![],
            };
            specs.push(TaskSpec{actor,domain:Domain::Forces,goal,claims,
                deadline:r.deadline,no_progress_limit:r.no_progress_limit});
        }
        let ids=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick).map_err(PlanError::Assign)?;
        self.remember_micro(w,&ids);
        let capture=*ids.last().expect("nonempty joint role set");
        let clearance=r.breaker.map(|_|ids[r.screens.len()]);
        self.joint_captures.insert(capture,joint::JointCapture{target:r.target,capture,
            screens:ids[..r.screens.len()].to_vec(),clearance,stage:Stage::Screening,
            screen_credit:false,clearance_credit:false});
        Ok(capture)
    }
    pub fn joint_capture(&self,id:TaskId)->Option<&super::joint::JointCapture>{
        self.joint_captures.get(&id)
    }
    pub fn cancel_joint_capture(&mut self,id:TaskId){
        if let Some(j)=self.joint_captures.remove(&id){
            for task in j.tasks(){if self.l2.task(task).is_some_and(|t|!t.state.terminal()){self.l2.cancel(task);}}
        }
    }
    fn joint_live(&self,w:&World,id:TaskId)->bool{
        self.l2.task(id).is_some_and(|t|self.ordinary_available(w,t.spec.actor)
            &&self.l2.permits(id,t.spec.actor,Domain::Forces,&w.authority,w.tick))
    }
    // Root may be quarantined by its own pending Capture attempt; keep its
    // support until a real effect, cancellation, authority loss or deadline.
    fn joint_root_live(&self,w:&World,id:TaskId)->bool{
        self.l2.task(id).is_some_and(|t|self.l2.permits(id,t.spec.actor,Domain::Forces,&w.authority,w.tick))
    }
    fn joint_screened(&self,w:&World,j:&super::joint::JointCapture)->bool{
        j.screens.iter().all(|&id|self.joint_live(w,id)&&self.l2.task(id)
            .is_some_and(|t|super::screen::ready(w,t.spec.actor,j.target)))
    }
    fn joint_cleared(&self,w:&World,j:&super::joint::JointCapture)->bool{
        self.l2.task(j.capture).is_some_and(|t|super::joint::access(w,t.spec.actor,j.target)==super::joint::Access::Open)
            &&j.clearance.is_none_or(|id|self.l2.task(id).is_some_and(|t|t.state==TaskState::Satisfied
                &&t.grant_epoch==w.authority.epoch&&w.authority.permits(t.spec.actor,Domain::Forces)))
    }
    fn joint_admitted(&self,w:&World,j:&super::joint::JointCapture,id:TaskId)->bool{
        if !self.joint_root_live(w,j.capture)||!super::joint::visible_prize(w,j.target)
            ||!j.screens.iter().all(|&s|self.joint_live(w,s)){return false;}
        if j.screens.contains(&id){return true;}
        if j.clearance==Some(id){
            return self.joint_live(w,id)&&self.joint_screened(w,j)
                &&self.l2.task(j.capture).is_some_and(|t|super::joint::access(w,t.spec.actor,j.target)==super::joint::Access::Blocked);
        }
        id==j.capture&&self.joint_live(w,id)&&self.joint_screened(w,j)&&self.joint_cleared(w,j)
            &&self.l2.task(id).is_some_and(|t|l0::asset_policy::admitted(w,t.spec.actor,j.target))
    }
    /// Review support before the root and all proposals. A departed role
    /// cancels the remainder; missing facts block instead of inventing effects.
    fn review_joint(&mut self,w:&World)->(BTreeSet<TaskId>,BTreeSet<TaskId>){
        use super::joint::Stage;
        let mut managed=BTreeSet::new();let mut allowed=BTreeSet::new();
        let ops:Vec<_>=self.joint_captures.values().cloned().collect();
        for mut j in ops {
            managed.extend(j.tasks());
            if !self.joint_root_live(w,j.capture){self.cancel_joint_capture(j.capture);continue;}
            let root=self.l2.task(j.capture).expect("live joint root").clone();
            let effect=observe_goal(&root,w);
            if matches!(effect,Evidence::Satisfied|Evidence::Impossible){
                self.l2.observe_revision(root.id,root.revision,effect,w.tick);
                self.cancel_joint_capture(j.capture);continue;
            }
            for id in j.screens.iter().copied().chain(j.clearance) {
                if let Some(task)=self.l2.task(id).filter(|t|t.state.active()).cloned(){
                    let observed=observe_goal(&task,w);
                    let evidence=if !super::joint::visible_prize(w,j.target){Evidence::Unknown}
                        else if j.clearance==Some(id)&&observed==Evidence::Satisfied {
                            if super::joint::access(w,root.spec.actor,j.target)==super::joint::Access::Open {
                                Evidence::Satisfied
                            }else{Evidence::Unknown}
                        }else if self.joint_admitted(w,&j,id){observed}else{Evidence::Unknown};
                    self.l2.observe_revision(id,task.revision,evidence,w.tick);
                }
            }
            let failed=!j.screens.iter().all(|&id|self.joint_live(w,id))
                ||j.clearance.is_some_and(|id|!self.l2.task(id).is_some_and(|t|
                    t.grant_epoch==w.authority.epoch&&w.authority.permits(t.spec.actor,Domain::Forces)
                    &&(t.state==TaskState::Satisfied||self.joint_live(w,id))));
            if failed{self.cancel_joint_capture(j.capture);continue;}
            let screened=self.joint_screened(w,&j);let cleared=self.joint_cleared(w,&j);
            let progress=(screened&&!j.screen_credit)||(cleared&&!j.clearance_credit);
            j.screen_credit|=screened;j.clearance_credit|=cleared;
            j.stage=if self.captures.reserved(j.target){Stage::AwaitingEvidence}
                else if !screened{Stage::Screening}else if !cleared{Stage::Clearance}else{Stage::Approach};
            let evidence=if progress{Evidence::Progress}
                else if self.joint_admitted(w,&j,j.capture){Evidence::Pending}else{Evidence::Unknown};
            self.l2.observe_revision(root.id,root.revision,evidence,w.tick);
            if !self.joint_root_live(w,j.capture){self.cancel_joint_capture(j.capture);continue;}
            for id in j.tasks(){if self.joint_admitted(w,&j,id){allowed.insert(id);}else{self.l2.blocked(id);}}
            self.joint_captures.insert(j.capture,j);
        }
        (managed,allowed)
    }
    /// Explicit L1 opt-in to short native-ready engagements during a Reach
    /// objective. Ordinary Reach, team tasks and noncombat service do not
    /// acquire this permission by accident.
    pub fn plan_combat_march(&mut self,mut intent:Intent,w:&World)->Result<TaskId,PlanError>{
        if !matches!(&intent.goal,Goal::Reach{..})||w.graph.is_some()
            ||intent.candidates.len()>l0::ordinary_policy::MAX_ACTORS{return Err(PlanError::NoCandidate);}
        intent.candidates.retain(|&a|self.ordinary_available(w,a)
            &&super::micro::march_admitted(w,a)&&w.actors.get(&a)
                .and_then(|u|u.movement.known()).is_some_and(|m|m.contains(&Mode::Native)));
        if intent.candidates.is_empty(){return Err(PlanError::NoCandidate);}
        let id=self.plan(intent,w)?;self.combat_marches.insert(id);Ok(id)
    }
    /// Explicit L1 permission for a native Reach or fixed Attack to use a
    /// current bounded psychic response (and fixed-target crush). Ordinary
    /// service, Guard, Screen and independent joint work never inherit it.
    pub fn plan_special(&mut self,mut intent:Intent,w:&World)->Result<TaskId,PlanError>{
        if !matches!(&intent.goal,Goal::Reach{..}|Goal::Attack{..})
            ||intent.candidates.len()>l0::ordinary_policy::MAX_ACTORS{return Err(PlanError::NoCandidate);}
        intent.candidates.retain(|&a|self.ordinary_available(w,a)&&super::special::admitted(w,a));
        if intent.candidates.is_empty(){return Err(PlanError::NoCandidate);}
        let id=self.plan(intent,w)?;self.special_tasks.insert(id);Ok(id)
    }
    /// Read-only economic raid suggestions for this explicit population and
    /// home. Remembered enemy IDs or unspecified fallback destinations never
    /// become orders.
    pub fn raid_advice(&self,w:&World,candidates:&BTreeSet<ActorId>,home:CellKey,xy:(u16,u16))
        ->Vec<super::raid::RaidAdvice>{
        if candidates.len()>super::raid::MAX_ACTORS{return Vec::new();}
        let eligible=candidates.iter().copied().filter(|&a|self.ordinary_available(w,a)
            &&!guard::has_non_guard_lease(&self.l2,a)
            &&!self.raid_ops.values().any(|op|op.assignments.contains_key(&a))).collect();
        super::raid::ranked(w,&eligible,home,xy).into_iter()
            .filter(|a|!self.ordinary_target_reserved(a.target)
                &&!self.raid_ops.values().any(|op|op.target==a.target)).collect()
    }
    pub fn raid_operation(&self,id:TaskId)->Option<&super::raid::RaidOperation>{self.raid_ops.get(&id)}
    /// Reserve one actual current local economic attacking cohort atomically;
    /// L1 explicitly names its fixed target, home and finite task budget.
    pub fn plan_raid(&mut self,w:&World,mut r:super::raid::RaidRequest)->Result<TaskId,PlanError>{
        use super::raid::{self,RaidOperation,RaidStage};
        if self.raid_ops.len()>=raid::MAX_OPERATIONS||r.candidates.len()>raid::MAX_ACTORS
            ||self.ordinary_target_reserved(r.target)||self.raid_ops.values().any(|op|op.target==r.target){
            return Err(PlanError::NoCandidate);
        }
        r.candidates.retain(|&a|self.ordinary_available(w,a)&&!guard::has_non_guard_lease(&self.l2,a)
            &&!self.raid_ops.values().any(|op|op.assignments.contains_key(&a)));
        let advice=raid::review(w,&r).ok_or(PlanError::NoCandidate)?;
        let mut specs=Vec::new();let mut replace=BTreeSet::new();
        for &actor in &advice.members{
            replace.extend(guard::replacement(&self.l2,actor));
            specs.push(TaskSpec{actor,domain:Domain::Forces,goal:Goal::Attack{target:r.target,risk:super::combat::Risk::Advance},
                claims:vec![],deadline:r.deadline,no_progress_limit:r.no_progress_limit});
        }
        let ids=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick).map_err(PlanError::Assign)?;
        self.remember_micro(w,&ids);
        let id=ids[0];
        self.raid_ops.insert(id,RaidOperation{id,target:r.target,home:r.home,home_xy:r.home_xy,
            stage:RaidStage::Raiding,assignments:advice.members.into_iter().zip(ids).collect(),
            deadline:r.deadline,no_progress_limit:r.no_progress_limit});
        Ok(id)
    }
    pub fn cancel_raid(&mut self,id:TaskId){
        if let Some(op)=self.raid_ops.remove(&id){for &t in op.assignments.values(){
            if self.l2.task(t).is_some_and(|x|!x.state.terminal()){self.l2.cancel(t);}
        }}
    }
    fn raid_live(&self,w:&World,op:&super::raid::RaidOperation)->BTreeSet<ActorId>{
        op.assignments.iter().filter(|entry|self.ordinary_available(w,*entry.0)
            &&self.l2.permits(*entry.1,*entry.0,Domain::Forces,&w.authority,w.tick))
            .map(|(&a,_)|a).collect()
    }
    fn raid_admitted(&self,w:&World,op:&super::raid::RaidOperation)->BTreeSet<TaskId>{
        if self.ordinary_target_reserved(op.target){return BTreeSet::new();}
        let live:BTreeSet<_>=self.raid_live(w,op).into_iter().filter(|a|{
            let Some(t)=op.assignments.get(a).and_then(|&id|self.l2.task(id))else{return false;};
            super::micro::permits_attack(w,*a,op.target,false,
                self.micro_required_tasks.contains(&t.id)||self.actors.requires_micro(t)).is_ok()
        }).collect();
        super::raid::continuing(w,op.target,&live,op.home,op.home_xy)
            .map(|advice|advice.members.iter().filter_map(|a|op.assignments.get(a).copied()).collect())
            .unwrap_or_default()
    }
    /// Observation before any member proposals. A positive danger turns an
    /// economic raid into explicit home Reach tasks. Only exact active raid
    /// leases may be replaced; missing current retreat evidence retains a
    /// blocked attack lease until timeout, never a new attack proposal.
    fn review_raids(&mut self,w:&World)->(BTreeSet<TaskId>,BTreeSet<TaskId>){
        use super::raid::{self,RaidStage,Review};
        let mut managed=BTreeSet::new();let mut allowed=BTreeSet::new();
        let ops:Vec<_>=self.raid_ops.values().cloned().collect();
        for mut op in ops{
            managed.extend(op.assignments.values().copied());
            let live=self.raid_live(w,&op);
            if op.stage==RaidStage::Raiding{
                let danger=live.iter().any(|&a|raid::standing(w,a)==Review::Threat
                    ||raid::pursuit(w,a,op.target)==Review::Threat||raid::weak(w,a))
                    ||raid::known_overmatched(w,op.target,&live)
                    ||raid::current(w).is_some_and(|f|f.rebuilding.known()==Some(&true))
                    ||self.ordinary_target_reserved(op.target)||raid::target_forbidden(w,op.target)
                    ||live.len()!=op.assignments.len();
                if danger{op.stage=RaidStage::Withdrawing;}
            }
            if op.stage==RaidStage::Withdrawing{
                let mut specs=Vec::new();let mut replace=BTreeSet::new();
                for &a in &live{
                    let old=op.assignments[&a];
                    if self.l2.task(old).is_some_and(|t|matches!(&t.spec.goal,Goal::Attack{target,..} if *target==op.target))
                        &&raid::retreat_admitted(w,a,op.home,op.home_xy){
                        replace.insert(old);
                        specs.push(TaskSpec{actor:a,domain:Domain::Forces,goal:Goal::Reach{cell:op.home,
                            xy:(i32::from(op.home_xy.0),i32::from(op.home_xy.1))},claims:vec![],
                            deadline:op.deadline,no_progress_limit:op.no_progress_limit});
                    }
                }
                if !specs.is_empty(){
                    let actors:Vec<_>=specs.iter().map(|s|s.actor).collect();
                    if let Ok(new)=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick){
                        for (a,id) in actors.into_iter().zip(new){op.assignments.insert(a,id);managed.insert(id);}
                    }
                }
                for &id in op.assignments.values(){
                    let Some(t)=self.l2.task(id).filter(|t|t.state.active()).cloned()else{continue;};
                    let returning=matches!(&t.spec.goal,Goal::Reach{cell,..} if *cell==op.home);
                    let can_return=returning&&self.ordinary_available(w,t.spec.actor)
                        &&raid::retreat_admitted(w,t.spec.actor,op.home,op.home_xy);
                    let observed=if returning{observe_goal(&t,w)}else{Evidence::Unknown};
                    let evidence=if observed==Evidence::Satisfied||can_return{observed}else{Evidence::Unknown};
                    self.l2.observe_revision(id,t.revision,evidence,w.tick);
                    if can_return&&self.l2.permits(id,t.spec.actor,Domain::Forces,&w.authority,w.tick){allowed.insert(id);}
                    else{self.l2.blocked(id);}
                }
            }else{
                let admitted=self.raid_admitted(w,&op);
                for &id in op.assignments.values(){
                    let Some(t)=self.l2.task(id).filter(|t|t.state.active()).cloned()else{continue;};
                    let mut evidence=observe_goal(&t,w);
                    if !matches!(evidence,Evidence::Satisfied|Evidence::Impossible){
                        if !admitted.contains(&id){evidence=Evidence::Unknown;}
                        else if evidence==Evidence::Pending&&self.actors.observed_progress_scoped(&t,w,self.micro_required_tasks.contains(&id)){
                            evidence=Evidence::Progress;
                        }
                    }
                    self.l2.observe_revision(id,t.revision,evidence,w.tick);
                }
                let still=self.raid_live(w,&op);
                if still.len()!=op.assignments.len(){op.stage=RaidStage::Withdrawing;}
                else{allowed.extend(self.raid_admitted(w,&op));}
                for &id in op.assignments.values(){if !allowed.contains(&id){self.l2.blocked(id);}}
            }
            if op.assignments.values().all(|&id|!self.l2.task(id).is_some_and(|t|t.state.active())){
                for &id in op.assignments.values(){if self.l2.task(id).is_some_and(|t|!t.state.terminal()){self.l2.cancel(id);}}
                self.raid_ops.remove(&op.id);
            }else{self.raid_ops.insert(op.id,op);}
        }
        (managed,allowed)
    }
    /// Explicit strategic search request; no attack by remembered identity.
    pub fn maritime_search_candidates(&self,w:&World,s:&l0::naval::SearchSurvey)
        ->Vec<(ActorId,CellKey,l0::naval::Cell)>{
        l0::naval::search_candidates(w,&self.maritime,s)
    }
    /// Current visible fire candidates only; remembered contacts are excluded.
    pub fn maritime_fire_targets(&self,w:&World,actor:ActorId)
        ->Vec<(ActorId,l0::naval::Cell)>{
        l0::naval::visible_fire_targets(w,actor)
    }
    pub fn plan_maritime_search(&mut self,w:&World,s:&l0::naval::SearchSurvey,
        actor:ActorId,cell:CellKey,deadline:Tick)->Result<TaskId,PlanError>{
        let (_,_,xy)=self.maritime_search_candidates(w,s).into_iter()
            .find(|(a,c,_)|*a==actor&&*c==cell).ok_or(PlanError::NoCandidate)?;
        let task=self.plan(Intent{goal:Goal::Reach{cell,xy:(i32::from(xy.0),i32::from(xy.1))},
            candidates:vec![actor],deadline,no_progress_limit:180},w)?;
        self.maritime_searches.insert(task,xy);
        Ok(task)
    }
    /// Explicit L1 paired warp. The native formation is frozen at assignment.
    /// Both clicks and all independent Forces reservations share one L2
    /// transaction for the initial source/member ownership.
    pub fn plan_chrono(&mut self,w:&World,r:super::chrono_ops::Request)->Result<TaskId,PlanError>{
        use super::chrono_ops::{self,Operation,Stage};
        if self.chronos.active_count()>=chrono_ops::MAX_OPERATIONS
            ||r.deadline.saturating_sub(w.tick)>chrono_ops::MAX_DURATION
            ||self.ordinary_target_reserved(r.target)||!self.ordinary_available(w,r.pair.source)
            ||self.chronos.active().any(|op|op.request.target==r.target){return Err(PlanError::NoCandidate);}
        let (formation,_)=chrono_ops::candidate(w,&r,None).ok_or(PlanError::NoCandidate)?;
        if formation.members.keys().any(|&a|!self.ordinary_available(w,a)||guard::has_non_guard_lease(&self.l2,a)
            ||super::micro::permits_attack(w,a,r.target,false,false).is_err()
            ||super::native_orders::check(w,a,&Action::Attack{target:r.target},false)==super::native_orders::Gate::Blocked){
            return Err(PlanError::NoCandidate);
        }
        let mut specs=vec![TaskSpec{actor:r.pair.source,domain:Domain::Abilities,
            goal:Goal::Launch{ability:r.pair.select,target:r.source_cell},claims:vec![],
            deadline:r.deadline,no_progress_limit:r.no_progress_limit}];
        let mut replace=guard::replacement(&self.l2,r.pair.source);
        for &a in formation.members.keys(){
            replace.extend(guard::replacement(&self.l2,a));
            specs.push(TaskSpec{actor:a,domain:Domain::Forces,goal:Goal::Attack{target:r.target,risk:super::combat::Risk::Advance},
                claims:vec![],deadline:r.deadline,no_progress_limit:r.no_progress_limit});
        }
        let ids=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick).map_err(PlanError::Assign)?;
        let id=ids[0];self.remember_micro(w,&ids[1..]);
        let assignments=formation.members.keys().copied().zip(ids.into_iter().skip(1)).collect();
        self.chronos.register(Operation{id,source_task:id,request:r,formation,assignments,
            stage:Stage::Selecting,source_attempt:None,warp_attempt:None,stopped:false,confirmed:BTreeSet::new()});
        Ok(id)
    }
    pub fn chrono_operation(&self,id:TaskId)->Option<&super::chrono_ops::Operation>{self.chronos.get(id)}
    pub fn cancel_chrono(&mut self,id:TaskId)->bool{self.chronos.cancel_task(id,&mut self.l2)}
    fn chrono_permitted(&self,w:&World)->BTreeSet<TaskId>{
        self.chronos.active().filter(|o|!self.ordinary_target_reserved(o.request.target)
            &&self.ordinary_available_without_chrono(w,o.request.pair.source)
            &&o.assignments.keys().all(|&a|self.ordinary_available_without_chrono(w,a)))
            .map(|o|o.id).collect()
    }
    pub fn plan_ability(&mut self,w:&World,f:&super::ability::AbilityFrame,
        d:super::ability::AbilityDecision)->Result<TaskId,AssignError>{
        if !self.lifecycle.planning_allowed(w,d.source)||self.chronos.reserved(d.source)||self.recovery_reserved(d.source)||self.captures.reserved(d.source)
            ||self.transit.reserved(d.source)||self.production.pending_on(d.source)
            ||self.teams.owner(d.source).is_some(){return Err(AssignError::Unauthorized);}
        self.abilities.plan(w,f,d,&mut self.l2)
    }
    /// Actual L2 capture/recovery claims veto typed collateral scoring,
    /// not just a host's pre-aggregated protection label.
    fn area_protected(&self,w:&World)->BTreeSet<ActorId>{
        w.super_area.as_ref().filter(|f|f.observed_at==w.tick&&f.offers.len()<=super::super_ops::MAX_OFFERS)
            .into_iter().flat_map(|f|f.offers.values()).filter(|o|o.rows.len()<=super::super_ops::MAX_ROWS)
            .flat_map(|o|o.rows.iter().map(|r|r.actor)).filter(|&a|self.ordinary_target_reserved(a)).collect()
    }
    pub fn area_ability_advice(&self,w:&World,source:ActorId,ability:super::ability::AbilityId,
        kind:super::super_ops::AreaKind,min_net:i64)->Vec<super::super_ops::Advice>{
        super::super_ops::ranked(w,source,ability,kind,&self.area_protected(w),&BTreeSet::new(),min_net)
    }
    /// Explicit L1 native typed launch, same AbilityBook/receipt as an
    /// existing generic ability. Kind and exact target are rechecked at drive.
    pub fn plan_area_ability(&mut self,w:&World,f:&super::ability::AbilityFrame,
        d:super::ability::AbilityDecision,kind:super::super_ops::AreaKind)->Result<TaskId,AssignError>{
        if !self.lifecycle.planning_allowed(w,d.source)||self.chronos.reserved(d.source)||self.recovery_reserved(d.source)||self.captures.reserved(d.source)
            ||self.transit.reserved(d.source)||self.production.pending_on(d.source)
            ||self.teams.owner(d.source).is_some(){return Err(AssignError::Unauthorized);}
        let protected=self.area_protected(w);
        self.abilities.plan_policy(w,f,d,super::ability::LaunchPolicy::Typed(kind),&protected,&mut self.l2)
    }
    /// L1 explicitly chooses source, exact strike target, members and homes.
    /// Source and all member leases are acquired in one L2 transaction.
    pub fn plan_shield_strike(&mut self,w:&World,f:&super::ability::AbilityFrame,
        r:super::shield_ops::Request)->Result<TaskId,PlanError>{
        use super::{ability::{AbilityBook,LaunchPolicy},shield_ops::{self,Operation,Stage}};
        if self.shield_ops.len()>=shield_ops::MAX_OPERATIONS||self.ordinary_target_reserved(r.target)
            ||!self.ordinary_available(w,r.launch.source)
            ||self.shield_ops.values().any(|op|op.request.target==r.target
                ||op.assignments.keys().any(|a|r.homes.contains_key(a)))
            ||r.homes.keys().any(|&a|!self.ordinary_available(w,a)||guard::has_non_guard_lease(&self.l2,a))
            ||r.homes.iter().any(|(&a,h)|!self.shield_native_ready(w,a,r.target,h.cell,false))
            ||!shield_ops::feasible(w,&r,true,&BTreeSet::new()){
            return Err(PlanError::NoCandidate);
        }
        let policy=LaunchPolicy::PreparedCurtain(r.homes.keys().copied().collect());
        if !AbilityBook::valid(w,f,r.launch,&policy,&self.area_protected(w)){return Err(PlanError::NoCandidate);}
        let mut replace=guard::replacement(&self.l2,r.launch.source);
        let mut specs=vec![TaskSpec{actor:r.launch.source,domain:Domain::Abilities,
            goal:Goal::Launch{ability:r.launch.ability,target:r.launch.target},claims:vec![],
            deadline:r.launch.deadline,no_progress_limit:600}];
        for &a in r.homes.keys(){
            replace.extend(guard::replacement(&self.l2,a));
            specs.push(TaskSpec{actor:a,domain:Domain::Forces,goal:Goal::Attack{target:r.target,risk:super::combat::Risk::Advance},
                claims:vec![],deadline:r.deadline,no_progress_limit:r.no_progress_limit});
        }
        let ids=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick).map_err(PlanError::Assign)?;
        let id=ids[0];
        self.abilities.register(id,r.launch,policy);
        self.remember_micro(w,&ids[1..]);
        let assignments=r.homes.keys().copied().zip(ids.into_iter().skip(1)).collect();
        self.shield_ops.insert(id,Operation{id,request:r,assignments,stage:Stage::Waiting,
            attempt:None,confirmed:BTreeSet::new()});
        Ok(id)
    }
    pub fn shield_operation(&self,id:TaskId)->Option<&super::shield_ops::Operation>{self.shield_ops.get(&id)}
    pub fn cancel_shield(&mut self,id:TaskId){
        if let Some(op)=self.shield_ops.remove(&id){
            self.l2.cancel(id);
            for &t in op.assignments.values(){self.l2.cancel(t);}
        }
    }
    fn shield_live(&self,w:&World,op:&super::shield_ops::Operation)->BTreeSet<ActorId>{
        op.assignments.iter().filter(|(a,t)|self.ordinary_available(w,**a)
            &&self.l2.permits(**t,**a,Domain::Forces,&w.authority,w.tick))
            .map(|(&a,_)|a).collect()
    }
    fn shield_strict(&self,op:&super::shield_ops::Operation)->BTreeSet<ActorId>{
        op.assignments.iter().filter(|(_,id)|self.micro_required_tasks.contains(*id)
            ||self.l2.task(**id).is_some_and(|t|self.actors.requires_micro(t)))
            .map(|(&a,_)|a).collect()
    }
    fn shield_native_ready(&self,w:&World,a:ActorId,target:ActorId,home:CellKey,required:bool)->bool{
        use super::native_orders::{check,Gate};
        check(w,a,&Action::Attack{target},required)!=Gate::Blocked
            &&check(w,a,&Action::Move{to:home,mode:Mode::Native},required)!=Gate::Blocked
    }
    fn shield_launches(&self,w:&World)->BTreeSet<TaskId>{
        self.shield_ops.values().filter(|op|op.stage==super::shield_ops::Stage::Waiting
            &&!self.ordinary_target_reserved(op.request.target)
            &&self.shield_live(w,op).len()==op.assignments.len()
            &&op.assignments.iter().all(|(&a,&id)|self.shield_native_ready(w,a,op.request.target,
                op.request.homes[&a].cell,self.native_required_tasks.contains(&id)))
            &&super::shield_ops::feasible(w,&op.request,true,&self.shield_strict(op)))
            .map(|op|op.id).collect()
    }
    /// Applied launch and each exact member's new effect are independently
    /// verified. No attack before both; exit is irreversible, even if a
    /// later observation improves the estimate.
    fn review_shields(&mut self,w:&World)->(BTreeMap<TaskId,super::shield_ops::Key>,BTreeSet<TaskId>){
        use super::{ability::{LaunchEffect,LaunchState},shield_ops::{self,Stage}};
        let mut managed=BTreeMap::new();let mut allowed=BTreeSet::new();
        let ops:Vec<_>=self.shield_ops.values().cloned().collect();
        for mut op in ops{
            let key=op.request.key();
            managed.extend(op.assignments.values().map(|&id|(id,key)));
            let live=self.shield_live(w,&op);
            if op.stage==Stage::Waiting{
                match self.abilities.job(op.id).map(|j|j.state){
                    Some(LaunchState::Pending(a))=>{op.attempt=Some(a);}
                    Some(LaunchState::Settled(LaunchEffect::Applied))=>{
                        if let Some(a)=op.attempt{
                            for &member in &live{
                                if shield_ops::confirms(w,key,member,a){op.confirmed.insert(member);}
                            }
                        }
                        if op.confirmed.len()==op.assignments.len()&&live.len()==op.assignments.len()
                            &&!self.ordinary_target_reserved(key.target)
                            &&shield_ops::feasible(w,&op.request,false,&self.shield_strict(&op)){
                            op.stage=Stage::Striking;
                        }else if live.len()!=op.assignments.len()||op.confirmed.len()==op.assignments.len()
                            ||op.attempt.is_none_or(|a|w.tick.saturating_sub(a.tick)>shield_ops::RECEIPT_LIMIT){
                            op.stage=Stage::Withdrawing;
                        }
                    }
                    Some(LaunchState::Waiting)=>{}
                    _=>{self.cancel_shield(op.id);continue;}
                }
            }
            if op.stage==Stage::Striking&&(live.len()!=op.assignments.len()
                ||self.ordinary_target_reserved(key.target)
                ||op.assignments.iter().any(|(&a,&id)|!self.shield_native_ready(w,a,key.target,
                    op.request.homes[&a].cell,self.native_required_tasks.contains(&id)))
                ||!shield_ops::feasible(w,&op.request,false,&self.shield_strict(&op))){
                op.stage=Stage::Withdrawing;
            }
            if op.stage==Stage::Withdrawing{
                let mut specs=Vec::new();let mut replace=BTreeSet::new();
                for &a in &live{
                    let old=op.assignments[&a];let home=op.request.homes[&a];
                    if !op.confirmed.contains(&a){self.l2.cancel(old);continue;}
                    if self.l2.task(old).is_some_and(|t|matches!(&t.spec.goal,Goal::Attack{target,..} if *target==key.target))
                        &&shield_ops::retreat_admitted(w,key,a,home){
                        replace.insert(old);
                        specs.push(TaskSpec{actor:a,domain:Domain::Forces,goal:Goal::Reach{cell:home.cell,
                            xy:(i32::from(home.xy.0),i32::from(home.xy.1))},claims:vec![],
                            deadline:op.request.deadline,no_progress_limit:op.request.no_progress_limit});
                    }
                }
                if !specs.is_empty(){
                    let actors:Vec<_>=specs.iter().map(|s|s.actor).collect();
                    if let Ok(ids)=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick){
                        self.remember_micro(w,&ids);
                        for (a,id) in actors.into_iter().zip(ids){
                            if self.native_required_tasks.contains(&op.assignments[&a]){self.native_required_tasks.insert(id);}
                            op.assignments.insert(a,id);managed.insert(id,key);
                        }
                    }
                }
                for (&a,&id) in &op.assignments{
                    let Some(t)=self.l2.task(id).filter(|t|t.state.active()).cloned()else{continue;};
                    let home=op.request.homes[&a];
                    let returning=matches!(&t.spec.goal,Goal::Reach{cell,..} if *cell==home.cell);
                    let admissible=returning&&self.ordinary_available(w,a)&&shield_ops::retreat_admitted(w,key,a,home);
                    let evidence=if returning&&shield_ops::returned(w,key,a,home){Evidence::Satisfied}
                        else if admissible{match observe_goal(&t,w){Evidence::Satisfied=>Evidence::Pending,e=>e}}
                        else{Evidence::Unknown};
                    self.l2.observe_revision(id,t.revision,evidence,w.tick);
                    if admissible&&self.l2.permits(id,a,Domain::Forces,&w.authority,w.tick){allowed.insert(id);}
                }
            }else{
                for &id in op.assignments.values(){
                    let Some(t)=self.l2.task(id).filter(|t|t.state.active()).cloned()else{continue;};
                    let evidence=if op.stage==Stage::Striking{
                        if self.actors.observed_progress_scoped(&t,w,self.micro_required_tasks.contains(&id)){Evidence::Progress}
                        else{Evidence::Pending}
                    }else{Evidence::Unknown};
                    self.l2.observe_revision(id,t.revision,evidence,w.tick);
                }
                if op.stage==Stage::Striking{
                    if self.shield_live(w,&op).len()==op.assignments.len(){allowed.extend(op.assignments.values().copied());}
                    else{op.stage=Stage::Withdrawing;}
                }
            }
            if op.assignments.values().all(|&id|!self.l2.task(id).is_some_and(|t|t.state.active())){
                self.cancel_shield(op.id);
            }else{self.shield_ops.insert(op.id,op);}
        }
        (managed,allowed)
    }
    pub fn ability_job(&self,id:TaskId)->Option<&super::ability::LaunchJob>{
        self.abilities.job(id)
    }
    pub fn plan(&mut self, intent: Intent, world: &World) -> Result<TaskId, PlanError> {
        if matches!(&intent.goal,Goal::Capture{target} if self.captures.reserved(*target)||self.recovery_reserved(*target))
            ||matches!(&intent.goal,Goal::Attack{target,..} if self.ordinary_target_reserved(*target)){
            return Err(PlanError::NoCandidate);
        }
        for c in l0::task_candidates(world, &intent.goal, &intent.candidates) {
            if !self.lifecycle.planning_allowed(world,c.actor)||self.ability_reserved(c.actor)||self.recovery_reserved(c.actor)||self.captures.reserved(c.actor) || self.transit.reserved(c.actor) || self.teams.owner(c.actor).is_some() || self.production.pending_on(c.actor)
                || (self.production.is_delivered(c.actor)
                    && !world.production.handoff_ready.contains(&c.actor)) { continue; }
            let spec = TaskSpec {
                actor: c.actor,
                domain: Domain::Forces,
                goal: intent.goal.clone(),
                claims: match &intent.goal {
                    Goal::Breach{target}=>vec![Resource::Shared(format!("ra2:breach:{}:{}:{}",target.session,target.native,target.incarnation))],
                    Goal::Capture{target}=>vec![Resource::Shared(format!("ra2:capture:{}:{}:{}",target.session,target.native,target.incarnation))],
                    _=>vec![],
                },
                deadline: intent.deadline,
                no_progress_limit: intent.no_progress_limit,
            };
            let replace=guard::replacement(&self.l2,c.actor);
            match self.l2.assign_replacing(vec![spec], &replace, &world.authority, world.tick) {
                Ok(ids) => {self.remember_micro(world,&ids);return Ok(ids[0]);},
                Err(AssignError::Conflict(_)) => continue,
                Err(e) => return Err(PlanError::Assign(e)),
            }
        }
        Err(PlanError::NoCandidate)
    }
    /// Explicit site-clearance request for a currently paid structure.
    /// Atomic assignment; existing non-guard commitments are not displaced.
    pub fn clear_paid_site(&mut self,decision:DecisionId,site:CellKey,w:&World)
        ->Result<Vec<TaskId>,PlanError>{
        let o=self.production.get(decision).ok_or(PlanError::NoCandidate)?;
        let job=o.site.as_ref().ok_or(PlanError::NoCandidate)?;
        if !matches!(o.state,super::production::ProductionState::Running|super::production::ProductionState::Queued)
            ||matches!(job.phase,super::placement_job::SitePhase::Awaiting(_)|super::placement_job::SitePhase::Placed(_))
            ||w.tick>=o.decision.deadline{return Err(PlanError::NoCandidate);}
        let frame=w.production.placement.as_ref().filter(|f|f.observed_at==w.tick)
            .ok_or(PlanError::NoCandidate)?;
        if frame.ready.get(&job.paid.ticket)!=Some(&job.paid){return Err(PlanError::NoCandidate);}
        let blocked=frame.blocked.get(&(job.paid.ticket,site)).filter(|b|b.cell==site)
            .ok_or(PlanError::NoCandidate)?;
        let posts=super::placement_job::evacuation(w,blocked).ok_or(PlanError::NoCandidate)?;
        let deadline=o.decision.deadline.min(w.tick.saturating_add(180));
        let mut specs=Vec::new();let mut replace=BTreeSet::new();
        for (actor,cell,xy) in posts{
            if self.ability_reserved(actor)||self.recovery_reserved(actor)||self.captures.reserved(actor)||self.transit.reserved(actor)
                ||self.teams.owner(actor).is_some()||self.production.pending_on(actor)
                ||super::mining::service_blocked(w,actor)||super::transport::service_blocked(w,actor)
                ||(self.production.is_delivered(actor)&&!w.production.handoff_ready.contains(&actor)){
                return Err(PlanError::NoCandidate);
            }
            replace.extend(guard::replacement(&self.l2,actor));
            specs.push(TaskSpec{actor,domain:Domain::Forces,goal:Goal::Reach{cell,xy},
                claims:vec![Resource::Shared(format!("ra2:evacuation:{}",cell.0))],
                deadline,no_progress_limit:180});
        }
        let ids=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick).map_err(PlanError::Assign)?;
        self.remember_micro(w,&ids);Ok(ids)
    }
    /// Current expansion posts after applying the controller's temporary
    /// blocked-site memory. The source survey remains immutable.
    pub fn expansion_candidates(
        &self, maker: ActorId, survey: &super::expansion::ExpansionSurvey, world: &World,
    ) -> Vec<super::expansion::ExpansionPost> {
        super::expansion::candidates(world, maker, survey).into_iter()
            .filter(|post| !self.expansion_site_blocked(post.xy, world.tick))
            .collect()
    }
    /// L1 explicitly chooses a surveyed expansion plot. L3 retains route autonomy.
    pub fn plan_expansion_travel(&mut self,maker:ActorId,cell:CellKey,
        survey:&super::expansion::ExpansionSurvey,deadline:Tick,w:&World)->Result<TaskId,PlanError>{
        let post=self.expansion_candidates(maker,survey,w).into_iter()
            .find(|p|p.cell==cell).ok_or(PlanError::NoCandidate)?;
        self.plan(Intent{goal:Goal::Reach{cell,xy:(i32::from(post.xy.0),i32::from(post.xy.1))},
            candidates:vec![maker],deadline,no_progress_limit:360},w)
    }
    pub fn plan_deployment(&mut self,maker:ActorId,cell:CellKey,
        survey:&super::expansion::ExpansionSurvey,deadline:Tick,w:&World)->Result<TaskId,PlanError>{
        let ty=*w.deploy.as_ref().filter(|f|f.observed_at==w.tick)
            .and_then(|f|f.makers.get(&maker)).and_then(Fact::known).ok_or(PlanError::NoCandidate)?;
        let task=self.plan_expansion_travel(maker,cell,survey,deadline,w)?;
        self.deployments.insert(maker,(task,super::expansion::Deployment::new(maker,cell,ty,deadline)));
        Ok(task)
    }
    pub fn deployment(&self,maker:ActorId)->Option<&super::expansion::Deployment>{
        self.deployments.get(&maker).map(|(_,d)|d)
    }
    /// Review a durable MCV appointment against the current host-resolved
    /// safety snapshot. The controller owns task cancellation and blocked-site
    /// memory; native order replacement remains the adapter's responsibility.
    pub fn review_expansion_maker(
        &mut self,
        maker: ActorId,
        input: &l0::maker_review::MakerReviewInput,
        world: &World,
    ) -> Option<l0::maker_review::MakerReviewDecision> {
        use l0::maker_review::review;
        if input.tick != world.tick || !world.authority.permits(maker, Domain::Forces) {
            return None;
        }
        self.blocked_expansion_sites.retain(|_, until| *until > world.tick);
        let live_makers: BTreeSet<_> = self.deployments.keys().copied().collect();
        self.maker_risk_retry.retain(|actor, _| *actor == maker || live_makers.contains(actor));
        let mut facts = input.clone();
        facts.journey_site_safe = facts.journey_site_safe && facts.journey.is_none_or(|cell|
            !self.blocked_expansion_sites.get(&cell).is_some_and(|until| *until > world.tick));
        facts.proposed_is_blocked = facts.proposed_is_blocked
            || matches!(facts.proposed, Some(l0::maker_review::MakerGoal::Move(cell))
                if self.blocked_expansion_sites.get(&cell).is_some_and(|until| *until > world.tick));
        facts.native_is_blocked = facts.native_is_blocked
            || facts.native_destination.is_some_and(|cell|
                self.blocked_expansion_sites.get(&cell).is_some_and(|until| *until > world.tick));
        facts.retry_after = facts.retry_after.max(self.maker_risk_retry.get(&maker).copied());
        let decision = review(&facts);
        if let Some((cell, until)) = decision.blocked_site {
            self.blocked_expansion_sites.insert(cell, until);
        }
        if let Some(retry_at) = decision.retry_at {
            self.maker_risk_retry.insert(maker, retry_at);
        }
        if decision.cancel_tracked_task {
            let mut cancelled = BTreeSet::new();
            // A submitted native Deploy is an unresolved side effect. Keep its
            // attempt and source lease until a receipt settles it; merely mark
            // the deployment so a NoEffect receipt cannot restart travel.
            let pending_deploy = self.deployments.get_mut(&maker).and_then(|(task, deployment)| {
                if matches!(deployment.phase, super::expansion::DeploymentPhase::Awaiting(_)) {
                    deployment.cancel_after_settlement = true;
                    Some(*task)
                } else {
                    None
                }
            });
            if pending_deploy.is_none() {
                if let Some((task, _)) = self.deployments.remove(&maker) {
                    cancelled.insert(task);
                }
            }
            for task in self.l2.open_ids() {
                if Some(task) != pending_deploy && self.l2.task(task).is_some_and(|tracked|
                    tracked.spec.actor == maker
                    && tracked.spec.domain == Domain::Forces
                    && matches!(&tracked.spec.goal, Goal::Reach { .. })) {
                    cancelled.insert(task);
                }
            }
            for task in cancelled { self.l2.cancel(task); }
        }
        Some(decision)
    }

    /// Apply a policy-selected escape move as a fresh L2 travel task.
    /// `native_cells` is supplied by the adapter after validating that each
    /// policy coordinate maps to a current native cell reference. Stop/order
    /// replacement remains a host action and is deliberately not fabricated.
    pub fn apply_maker_escape(
        &mut self,
        maker: ActorId,
        decision: &l0::maker_review::MakerReviewDecision,
        native_cells: &BTreeMap<(u16,u16), CellKey>,
        deadline: Tick,
        world: &World,
    ) -> Result<Option<TaskId>, PlanError> {
        let Some(l0::maker_review::MakerGoal::Move(cell)) = decision.replacement else {
            return Ok(None);
        };
        let native = *native_cells.get(&cell).ok_or(PlanError::NoCandidate)?;
        let xy = (i32::from(cell.0), i32::from(cell.1));
        self.plan(Intent {
            goal: Goal::Reach { cell: native, xy },
            candidates: vec![maker],
            deadline,
            no_progress_limit: 180,
        }, world).map(Some)
    }
    pub fn expansion_site_blocked(&self, cell: (u16,u16), now: Tick) -> bool {
        self.blocked_expansion_sites.get(&cell).is_some_and(|until| *until > now)
    }
    fn drive_deployments(&mut self,w:&World,sink:&mut impl CommandSink<Action>,remaining:&mut usize){
        use super::expansion::DeploymentPhase;
        self.yard_commitments.expire(w.tick);
        let mut retire = Vec::new();
        for (&maker,(id,d)) in &mut self.deployments{
            if let Some(f)=w.deploy.as_ref(){
                if d.settle(w.tick,f,&w.deploy_receipts){
                    if let DeploymentPhase::Completed(yard)=d.phase{
                        self.yard_commitments.protect(yard,w.tick);
                        self.l2.cancel(*id);
                    }
                    if d.retire_after_review() {
                        self.l2.cancel(*id);
                        retire.push(maker);
                    }
                }
            }
            if d.phase!=DeploymentPhase::Travelling{continue;}
            let Some(t)=self.l2.task(*id) else{d.phase=DeploymentPhase::Paused;continue;};
            if !t.state.active()||w.tick>=d.deadline{d.phase=DeploymentPhase::Paused;continue;}
            if *remaining==0{continue;}
            let Some(f)=w.deploy.as_ref() else{continue;};
            let Some(a)=d.proposal(w,f,*id,t.revision) else{continue;};
            let p=Proposal{task:*id,revision:t.revision,actor:maker,domain:Domain::Forces,action:Action::Deploy{attempt:a}};
            if w.native_orders.contains_key(&maker){self.native_required_tasks.insert(*id);}
            if super::native_orders::check(w,maker,&p.action,self.native_required_tasks.contains(id))!=super::native_orders::Gate::Allow{
                self.l2.blocked(*id);continue;
            }
            if matches!(self.gateway.submit(&self.l2,&w.authority,w.tick,p,sink),Submit::Submitted|Submit::Rejected){
                d.record(a);*remaining-=1;
            }
        }
        for maker in retire { self.deployments.remove(&maker); }
    }
    pub fn plan_transport(&mut self,p:ActorId,c:ActorId,d:CellKey,deadline:Tick,
        no_progress_limit:Tick,w:&World)->Result<(TaskId,TaskId),PlanError>{
        if !super::transport::eligible(w,p,c,d) {return Err(PlanError::NoCandidate);}
        for a in [p,c] {
            if self.ability_reserved(a)||self.recovery_reserved(a)||self.captures.reserved(a)||self.transit.reserved(a) || super::transport::service_blocked(w,a) || self.teams.owner(a).is_some() || self.production.pending_on(a)
                || super::mining::service_blocked(w,a)
                || (self.production.is_delivered(a)&&!w.production.handoff_ready.contains(&a)){
                return Err(PlanError::NoCandidate);
            }
        }
        let specs=vec![
            TaskSpec{actor:p,domain:Domain::Forces,goal:Goal::Ride{carrier:c,destination:d},claims:vec![],deadline,no_progress_limit},
            TaskSpec{actor:c,domain:Domain::Forces,goal:Goal::Carry{passenger:p,destination:d},claims:vec![],deadline,no_progress_limit}
        ];
        let mut replace=guard::replacement(&self.l2,p);
        replace.extend(guard::replacement(&self.l2,c));
        let ids=self.l2.assign_replacing(specs,&replace,&w.authority,w.tick).map_err(PlanError::Assign)?;
        self.remember_micro(w,&ids);
        self.transport_pairs.push((ids[0],ids[1]));
        Ok((ids[0],ids[1]))
    }
    pub fn recovery(&self,yard:ActorId)->Option<&super::recovery::Recovery>{self.recoveries.get(&yard)}
    fn recovery_reserved(&self,a:ActorId)->bool{
        self.deployments.get(&a).is_some_and(|(_,d)| !matches!(d.phase,super::expansion::DeploymentPhase::Completed(_))) || self.recoveries.values().any(|r|r.stage!=super::recovery::RecoveryStage::Completed&&(r.yard==a||r.successor==Some(a)))
    }
    pub fn plan_recovery(&mut self,yard:ActorId,home:CellKey,xy:(i32,i32),deadline:Tick,
        no_progress_limit:Tick,w:&World)->Result<TaskId,PlanError>{
        use super::recovery::*;
        if self.ability_reserved(yard)||self.yard_commitments.committed(yard,w.tick)||!packable(w,yard)||self.recoveries.contains_key(&yard)||self.captures.reserved(yard)
            ||self.transit.reserved(yard)||self.production.pending_on(yard)||self.teams.owner(yard).is_some(){
            return Err(PlanError::NoCandidate);
        }
        let spec=TaskSpec{actor:yard,domain:Domain::Forces,goal:Goal::Pack,claims:vec![],deadline,no_progress_limit};
        let replace=guard::replacement(&self.l2,yard);
        let task=self.l2.assign_replacing(vec![spec],&replace,&w.authority,w.tick).map_err(PlanError::Assign)?[0];
        self.remember_micro(w,&[task]);
        self.recoveries.insert(yard,Recovery{yard,home,xy,deadline,no_progress_limit,epoch:w.authority.epoch,task,
            screens:vec![],clearance:None,attempt:None,successor:None,stage:RecoveryStage::Packing});
        Ok(task)
    }
    fn available_recovery_anchors(&self, world: &World) -> BTreeSet<ActorId> {
        world.yard_recovery.as_ref().into_iter().flat_map(|f| f.yards.keys().copied())
            .filter(|&a| !self.recovery_reserved(a)
                && !self.yard_commitments.committed(a,world.tick)
                && !self.captures.reserved(a)).collect()
    }
    /// Explicit remote salvage request. Retain a different currently owned
    /// anchor and a native verified exit, then reuse the existing exact
    /// PackReceipt -> successor -> return task sequence.
    pub fn plan_remote_yard_recovery(&mut self, world: &World, yard: ActorId,
        preferred: Option<ActorId>, deadline: Tick, no_progress_limit: Tick)
        -> Result<TaskId, PlanError>
    {
        use super::recovery::RecoveryStage;
        if self.ability_reserved(yard) || self.recoveries.values().any(|r|
            r.stage==RecoveryStage::Packing || (r.attempt.is_some() && r.successor.is_none())) {
            return Err(PlanError::NoCandidate);
        }
        let advice = l0::asset_recovery_policy::advise(world,yard,preferred,&self.available_recovery_anchors(world))
            .ok_or(PlanError::NoCandidate)?;
        let id = self.plan_recovery(yard,advice.post,(i32::from(advice.xy.0),i32::from(advice.xy.1)),
            deadline,no_progress_limit,world)?;
        self.remote_recovery.insert(yard,advice);
        Ok(id)
    }
    fn remote_recovery_admitted(&self, world: &World, task: TaskId) -> bool {
        use super::recovery::RecoveryStage;
        for (yard,advice) in &self.remote_recovery {
            let Some(r)=self.recoveries.get(yard).filter(|r|r.task==task) else{continue;};
            let anchors=self.available_recovery_anchors(world);
            return match r.stage {
                RecoveryStage::Packing => l0::asset_recovery_policy::pack_review(world,advice,&anchors),
                RecoveryStage::Returning => r.successor.is_some_and(|maker|
                    l0::asset_recovery_policy::return_review(world,advice,maker,&anchors)),
                _ => false,
            };
        }
        true
    }
    /// Explicit L1 objective: capture this yard and recover it to a fixed home.
    pub fn plan_capture_recovery(&mut self,yard:ActorId,candidates:Vec<ActorId>,home:CellKey,
        xy:(i32,i32),deadline:Tick,no_progress_limit:Tick,w:&World)->Result<TaskId,PlanError>{
        use super::recovery::*;
        if self.recoveries.contains_key(&yard)||self.captures.reserved(yard){
            return Err(PlanError::NoCandidate);
        }
        let task=self.plan(Intent{goal:Goal::Capture{target:yard},candidates,deadline,no_progress_limit},w)?;
        self.recoveries.insert(yard,Recovery{yard,home,xy,deadline,no_progress_limit,
            epoch:w.authority.epoch,task,screens:vec![],clearance:None,attempt:None,successor:None,stage:RecoveryStage::Capturing});
        Ok(task)
    }
    pub fn attach_screen(&mut self,yard:ActorId,candidates:Vec<ActorId>,w:&World)->Result<TaskId,PlanError>{
        let r=self.recoveries.get(&yard).ok_or(PlanError::NoCandidate)?;
        if r.stage!=super::recovery::RecoveryStage::Capturing||r.epoch!=w.authority.epoch{return Err(PlanError::NoCandidate);}
        let (deadline,no_progress_limit)=(r.deadline,r.no_progress_limit);
        let task=self.plan(Intent{goal:Goal::Screen{target:yard},candidates,deadline,no_progress_limit},w)?;
        self.recoveries.get_mut(&yard).unwrap().screens.push(task);
        Ok(task)
    }
    pub fn attach_clearance(&mut self,yard:ActorId,candidates:Vec<ActorId>,w:&World)->Result<TaskId,PlanError>{
        use super::recovery::RecoveryStage;
        let r=self.recoveries.get(&yard).ok_or(PlanError::NoCandidate)?;
        if r.stage!=RecoveryStage::Capturing||r.clearance.is_some()||r.epoch!=w.authority.epoch{
            return Err(PlanError::NoCandidate);
        }
        let (deadline,no_progress_limit)=(r.deadline,r.no_progress_limit);
        let task=self.plan(Intent{goal:Goal::Breach{target:yard},candidates,deadline,no_progress_limit},w)?;
        self.recoveries.get_mut(&yard).unwrap().clearance=Some(task);
        Ok(task)
    }
    fn reconcile_recoveries(&mut self,w:&World){
        use super::recovery::*;
        for r in self.recoveries.values_mut(){
            if matches!(r.stage,RecoveryStage::Completed|RecoveryStage::Paused){
                for &id in &r.screens{self.l2.cancel(id);}
                continue;
            }
            if r.screens.iter().any(|&id|!self.l2.task(id).is_some_and(|t|t.state.active())){
                self.l2.cancel(r.task);if let Some(id)=r.clearance{self.l2.cancel(id);}
                for &id in &r.screens{self.l2.cancel(id);}
                r.stage=RecoveryStage::Paused;continue;
            }
            if r.successor.is_none(){
                if let Some(a)=r.attempt {
                    if let Some(next)=successor(w,a){r.successor=Some(next);}
                }
            }
            if r.epoch!=w.authority.epoch||w.tick>=r.deadline{
                self.l2.cancel(r.task);if let Some(id)=r.clearance{self.l2.cancel(id);}for &id in &r.screens{self.l2.cancel(id);}r.stage=RecoveryStage::Paused;continue;
            }
            if r.stage==RecoveryStage::Capturing {
                if let Some(id)=r.clearance{
                    if self.l2.task(id).is_none_or(|t|!t.state.active()&&t.state!=TaskState::Satisfied){
                        self.l2.cancel(r.task);r.stage=RecoveryStage::Paused;continue;
                    }
                }
                let Some(t)=self.l2.task(r.task) else {r.stage=RecoveryStage::Paused;continue;};
                if t.state==TaskState::Satisfied {
                    if !packable(w,r.yard)||self.captures.reserved(r.yard)
                        ||self.transit.reserved(r.yard)||self.production.pending_on(r.yard)
                        ||self.teams.owner(r.yard).is_some(){continue;}
                    let spec=TaskSpec{actor:r.yard,domain:Domain::Forces,goal:Goal::Pack,
                        claims:vec![],deadline:r.deadline,no_progress_limit:r.no_progress_limit};
                    let replace=guard::replacement(&self.l2,r.yard);
                    if let Ok(ids)=self.l2.assign_replacing(vec![spec],&replace,&w.authority,w.tick){
                        r.task=ids[0];r.stage=RecoveryStage::Packing;
                    }
                } else if !t.state.active(){if let Some(id)=r.clearance{self.l2.cancel(id);}r.stage=RecoveryStage::Paused;}
                continue;
            }
            if r.stage==RecoveryStage::Returning {
                if let Some(t)=self.l2.task(r.task){
                    if t.state==TaskState::Satisfied{r.stage=RecoveryStage::Completed;}
                    else if !t.state.active(){r.stage=RecoveryStage::Paused;}
                }
                continue;
            }
            if r.stage!=RecoveryStage::Packing{continue;}
            if !self.l2.task(r.task).is_some_and(|t|t.state.active()||t.state==TaskState::Satisfied){
                r.stage=RecoveryStage::Paused;continue;
            }
            let Some(next)=r.successor else {
                if !self.l2.task(r.task).is_some_and(|t|t.state.active()){r.stage=RecoveryStage::Paused;}
                continue;
            };
            if !owned(w,next)||!w.authority.permits(next,Domain::Forces)||self.abilities.reserved(next)||self.chronos.reserved(next){continue;}
            if self.transit.reserved(next)||self.captures.reserved(next)||self.production.pending_on(next)||self.teams.owner(next).is_some(){continue;}
            if let Some(t)=self.l2.task(r.task).cloned(){
                if t.state.active(){self.l2.observe_revision(r.task,t.revision,Evidence::Satisfied,w.tick);}
            }
            let spec=TaskSpec{actor:next,domain:Domain::Forces,goal:Goal::Reach{cell:r.home,xy:r.xy},
                claims:vec![],deadline:r.deadline,no_progress_limit:r.no_progress_limit};
            let replace=guard::replacement(&self.l2,next);
            if let Ok(ids)=self.l2.assign_replacing(vec![spec],&replace,&w.authority,w.tick){
                r.task=ids[0];r.stage=RecoveryStage::Returning;
            }
        }
    }
    pub fn pending_captures(&self)->&[super::capture::CaptureAttempt]{self.captures.pending()}
    pub fn pending_transit(&self)->&[super::transport::TransitAttempt]{self.transit.pending()}
    fn reconcile_transport(&mut self,w:&World){
        self.transit.reconcile(w);
        self.captures.reconcile(w);
        for &(p,c) in &self.transport_pairs {
            let valid=self.l2.task(p).zip(self.l2.task(c)).is_some_and(|(a,b)|
                a.state.active()&&b.state.active());
            if !valid {
                // A verified delivered pair may complete both tasks together.
                for id in [p,c] {
                    if let Some(t)=self.l2.task(id).cloned(){
                        if t.state.active(){
                            if super::transport::evidence(w,t.spec.actor,&t.spec.goal)==Evidence::Satisfied{
                                self.l2.observe_revision(id,t.revision,Evidence::Satisfied,w.tick);
                            }else{self.l2.cancel(id);}
                        }
                    }
                }
            }
        }
    }
    /// Current complete legal census with *actual* L2/service claims
    /// removed from the recruitable pool. Stock and availability differ.
    pub fn assist_report(&self,w:&World)->Option<&super::lifecycle::Report>{self.lifecycle.current_report(w)}
    fn review_assist(&mut self,w:&World){
        let Some(frame)=w.assist.as_ref()else{return;};
        let (Some(raw),Some(strategy))=(frame.census.as_ref(),frame.strategy.as_ref())else{return;};
        if raw.session!=frame.session{return;}
        let Some(c)=self.census(w,raw)else{return;};
        // Physical losses are not the same as advisory availability; only
        // currently effective L2 attack leases count toward attack membership.
        let attack_members=self.l2.active_ids().into_iter().filter(|&id|self.l2.task(id).is_some_and(|t|
            matches!(&t.spec.goal,Goal::Attack{..})&&!self.chronos.reserved(t.spec.actor)
            &&!self.shield_ops.values().any(|o|o.stage!=super::shield_ops::Stage::Striking&&o.assignments.values().any(|&task|task==id))
            &&c.units.get(&t.spec.actor).is_some_and(|u|u.combat&&matches!(u.presence,super::census::Presence::Field(_)))
            &&self.l2.permits(id,t.spec.actor,Domain::Forces,&w.authority,w.tick))).count();
        if self.lifecycle.review(w,&c,strategy,attack_members).is_some_and(|r|r.interrupt_savings){
            // Do not cancel queued/paid production; this is a soft saving appointment.
            self.expansion_funding.interrupt(w.tick);
        }
    }
    pub fn census(&self,w:&World,f:&super::census::CensusFrame)->Option<super::census::Census>{
        if f.own.len()>super::census::MAX_OWN{return None;}
        let excluded=f.own.keys().copied().filter(|&a|!self.ordinary_available(w,a)
            ||guard::has_non_guard_lease(&self.l2,a)).collect();
        super::census::Census::read(w,f,&excluded)
    }
    /// Explicit L1 alternative to pre-aggregated live economic counts.
    /// A stale/incomplete census never falls back to a fabricated zero.
    pub fn census_economic_step(&mut self,policy:&super::economy::EconomicPolicy,
        f:&super::census::CensusFrame,id:DecisionId,deadline:Tick,no_progress_limit:Tick,w:&World)
        ->Result<super::economy::EconomicReview,OrderError>{
        use super::economy::EconomicReview;
        if self.last_economic_review.is_some_and(|(epoch,t)|epoch==w.authority.epoch&&w.tick<=t){
            return Ok(EconomicReview::AlreadyReviewed);
        }
        if self.production.has_open_order(){return Ok(EconomicReview::ExistingCommitment);}
        let Some(c)=self.census(w,f)else{return Ok(EconomicReview::UnknownEvidence);};
        let Some(mut e)=super::economy::EconomicFrame::current(w).cloned()else{return Ok(EconomicReview::UnknownEvidence);};
        if e.ore.refineries.known()!=c.live.get(&super::economy::Role::Refinery){
            return Ok(EconomicReview::UnknownEvidence);
        }
        e.live=c.live;
        let Some(budget)=self.production.available_budget(w)else{return Ok(EconomicReview::UnknownEvidence);};
        let mut policy=policy.clone();
        if w.assist.as_ref().is_some_and(|f|f.strategy.is_some())||self.lifecycle.engaged()&&w.assist.is_none(){
            policy.permit_ore_expansion&=self.lifecycle.current_report(w).is_some_and(|r|r.may_expand);
        }
        let proposal=policy.review_frame(w,&e,budget,id,deadline,no_progress_limit,self.expansion_funding.reserve(w));
        self.settle_economic_review(w,id,proposal)
    }
    fn settle_economic_review(&mut self,w:&World,id:DecisionId,proposal:super::economy::EconomicReview)
        ->Result<super::economy::EconomicReview,OrderError>{
        use super::economy::EconomicReview;
        if let EconomicReview::Proposed{decision,..}=&proposal{
            if self.production.get(id).is_some(){return Err(OrderError::IdentityConflict);}
            self.production.accept(decision.clone(),w)?;
        }
        self.last_economic_review=Some((w.authority.epoch,w.tick));Ok(proposal)
    }
    /// Explicit L1 expansion purchase/save appointment. The current census,
    /// genuine native maker relation, safe ore and prospective site all gate
    /// the same purchase decision. The reserve is only same-tick advice.
    pub fn expansion_funding_step(&mut self,w:&World,raw:&super::census::CensusFrame,
        f:&super::expansion_funding::FundingFrame,id:DecisionId,deadline:Tick)
        ->Result<super::expansion_funding::FundingReview,OrderError>{
        use super::expansion_funding::FundingReview;
        if w.assist.as_ref().is_some_and(|f|f.strategy.is_some())||self.lifecycle.engaged()&&w.assist.is_none(){
            if !self.lifecycle.current_report(w).is_some_and(|r|r.may_expand){
                self.expansion_funding.interrupt(w.tick);return Ok(FundingReview::Declined);
            }
        }
        if f.observed_at!=w.tick||raw.observed_at!=w.tick||f.session!=raw.session
            ||!w.authority.allowed.iter().any(|(a,d)|a.session==f.session&&*d==Domain::Production){
            return Ok(FundingReview::Unknown);
        }
        if !self.expansion_funding.begin(w,f.session){return Ok(FundingReview::AlreadyReviewed);}
        if self.production.has_open_order(){self.expansion_funding.interrupt(w.tick);return Ok(FundingReview::ExistingCommitment);}
        let Some(c)=self.census(w,raw)else{self.expansion_funding.interrupt(w.tick);return Ok(FundingReview::Unknown);};
        let Some(budget)=self.production.available_budget(w)else{self.expansion_funding.interrupt(w.tick);return Ok(FundingReview::Unknown);};
        let excluded=raw.own.keys().copied().filter(|&a|!self.ordinary_available(w,a)
            ||guard::has_non_guard_lease(&self.l2,a)).collect();
        let review=self.expansion_funding.review(w,f,raw,&c,budget,id,deadline,&excluded);
        if let FundingReview::Proposed{decision,..}=&review{
            if self.production.get(id).is_some(){self.expansion_funding.interrupt(w.tick);return Err(OrderError::IdentityConflict);}
            self.production.accept(decision.clone(),w)?;
            self.expansion_funding.allocated();
        }
        Ok(review)
    }
    fn regional_front_needs(&self,w:&World,front:&OrdinaryFront)->bool{
        if self.ordinary_target_reserved(front.target){return false;}
        let live:BTreeSet<_>=front.assignments.iter().filter(|entry|
            self.ordinary_available(w,*entry.0)&&self.l2.permits(*entry.1,*entry.0,Domain::Forces,&w.authority,w.tick))
            .map(|(&a,_)|a).collect();
        if live.iter().any(|a|front.assignments.get(a).and_then(|&id|self.l2.task(id)).is_none_or(|t|
            super::micro::permits_attack(w,*a,front.target,false,
                self.micro_required_tasks.contains(&t.id)||self.actors.requires_micro(t)).is_err())){return false;}
        l0::ordinary_policy::reinforcement_need(w,front.target,front.minimum,&live).is_some()
    }
    /// Explicit L1 regional reinforcement purchase for an actual current
    /// understrength existing front. No speculative new objective or paid
    /// product redirection, and no native primary toggle is emitted.
    pub fn plan_regional_reinforcement(&mut self,w:&World,raw:&super::census::CensusFrame,
        front_id:TaskId,mut decision:ProductionDecision,f:&super::regional::ReinforcementFrame)
        ->Result<Option<super::regional::RegionalPlan>,OrderError>{
        if raw.observed_at!=w.tick||f.survey.observed_at!=w.tick||raw.session!=f.survey.target.session{return Ok(None);}
        if self.production.has_open_order(){return Ok(None);}
        let Some(front)=self.ordinary_fronts.get(&front_id)else{return Ok(None);};
        if front.target!=f.survey.target||self.ordinary_target_reserved(front.target){return Ok(None);}
        if !self.regional_front_needs(w,front){return Ok(None);}
        let Some(c)=self.census(w,raw)else{return Ok(None);};
        self.regional_director.scope(w,raw.session);
        self.regional_director.reconcile(w,&self.production);
        let excluded=raw.own.keys().copied().filter(|&a|!self.ordinary_available(w,a)
            ||guard::has_non_guard_lease(&self.l2,a)).collect();
        let Some(budget)=self.production.available_budget(w)else{return Ok(None);};
        let Some(price)=w.production.finance.as_ref().and_then(|x|x.cost(decision.product))else{return Ok(None);};
        if decision.reserve_credits<0||decision.max_unit_cost.is_some_and(|cap|cap<price){return Ok(None);}
        decision.reserve_credits=decision.reserve_credits.max(self.expansion_funding.reserve(w));
        if budget.reserving(decision.reserve_credits).free<price{return Ok(None);}
        decision.max_unit_cost=Some(price);
        let Some(plan)=self.regional_director.propose(w,raw,&c,front_id,decision,f,&excluded)else{return Ok(None);};
        if self.production.get(plan.decision.id).is_some(){return Err(OrderError::IdentityConflict);}
        self.production.accept(plan.decision.clone(),w)?;
        self.regional_director.record(w,&plan);
        Ok(Some(plan))
    }
    pub fn regional_delivery(&self,id:DecisionId)->Option<&super::regional::DeliveryRoute>{
        self.regional_director.route(id)
    }
    /// Explicit L1 handoff of only the exact receipt-bound delivered actor.
    /// Add one real task to the same front, which still goes through the
    /// whole-cohort strength gate on every update.
    pub fn plan_regional_delivery(&mut self,w:&World,raw:&super::census::CensusFrame,
        id:DecisionId,deadline:Tick,no_progress_limit:Tick)->Result<TaskId,PlanError>{
        self.regional_director.reconcile(w,&self.production);
        let route=self.regional_director.route(id).cloned().ok_or(PlanError::NoCandidate)?;
        let a=route.actor.ok_or(PlanError::NoCandidate)?;
        if route.epoch!=w.authority.epoch||w.tick>=route.until||a.session!=raw.session
            ||!w.production.handoff_ready.contains(&a)||self.ordinary_target_reserved(route.target)
            ||!self.ordinary_available(w,a)||guard::has_non_guard_lease(&self.l2,a){return Err(PlanError::NoCandidate);}
        let front=self.ordinary_fronts.get(&route.front).filter(|f|f.target==route.target
            &&!f.assignments.contains_key(&a)&&f.assignments.len()<l0::ordinary_policy::MAX_ACTORS
            &&f.assignments.iter().any(|(&member,&t)|self.l2.permits(t,member,Domain::Forces,&w.authority,w.tick)))
            .ok_or(PlanError::NoCandidate)?;
        if !self.regional_front_needs(w,front){return Err(PlanError::NoCandidate);}
        let c=self.census(w,raw).ok_or(PlanError::NoCandidate)?;
        if !c.units.get(&a).is_some_and(|u|u.product==route.product&&u.main_available&&u.ground)
            ||!raw.own.get(&a).is_some_and(|u|u.busy.known()==Some(&false))
            ||!super::combat::CombatFrame::current(w).and_then(|f|f.actors.get(&a))
                .is_some_and(|u|u.native_target.known()==Some(&None))
            ||!l0::ordinary_policy::reinforcement_candidate(w,a,route.target){return Err(PlanError::NoCandidate);}
        let t=self.plan(Intent{goal:Goal::Attack{target:route.target,risk:super::combat::Risk::Cautious},
            candidates:vec![a],deadline,no_progress_limit:no_progress_limit.min(l0::ordinary_policy::STALL)},w)?;
        self.ordinary_fronts.get_mut(&route.front).expect("validated front").assignments.insert(a,t);
        self.regional_director.consume(id);
        Ok(t)
    }
    pub fn production_budget(&self,world:&World)->Option<l0::finance::Budget> {
        self.production.available_budget(world)
    }
    /// Explicit L1 strategy invocation by a legal controller. The guest does
    /// not enable economic automation until native facts/commands are wired.
    /// Serial strategic review is intentional: don't multiply an unresolved
    /// strategic order each time a snapshot repeats.
    pub fn economic_step(&mut self,policy:&super::economy::EconomicPolicy,
        id:DecisionId,deadline:Tick,no_progress_limit:Tick,world:&World)
        ->Result<super::economy::EconomicReview,OrderError>
    {
        use super::economy::EconomicReview;
        if self.last_economic_review.is_some_and(|(epoch,t)|epoch==world.authority.epoch && world.tick<=t) {
            return Ok(EconomicReview::AlreadyReviewed);
        }
        if self.production.has_open_order() {return Ok(EconomicReview::ExistingCommitment);}
        let Some(budget)=self.production.available_budget(world) else {return Ok(EconomicReview::UnknownEvidence);};
        let Some(frame)=super::economy::EconomicFrame::current(world)else{return Ok(EconomicReview::UnknownEvidence);};
        let mut policy=policy.clone();
        if world.assist.as_ref().is_some_and(|f|f.strategy.is_some())||self.lifecycle.engaged()&&world.assist.is_none(){
            policy.permit_ore_expansion&=self.lifecycle.current_report(world).is_some_and(|r|r.may_expand);
        }
        let proposal=policy.review_frame(world,frame,budget,id,deadline,no_progress_limit,self.expansion_funding.reserve(world));
        self.settle_economic_review(world,id,proposal)
    }
    pub fn accept_production(&mut self, decision: ProductionDecision, world: &World)
        -> Result<DecisionId, OrderError> { self.production.accept(decision, world) }
    /// Optional L1 capacity review; never creates an investment from L2.
    pub fn service_investment_step(&mut self,w:&World,f:&super::investment::ServiceFrame,
        reserve:i32,id:DecisionId,deadline:Tick)->Result<Option<DecisionId>,OrderError>{
        self.service_investment.observe(w,f);
        if reserve<0{return Ok(None);}
        if self.production.has_open_order(){return Ok(None);}
        let Some(budget)=self.production.available_budget(w) else{return Ok(None);};
        let Some(d)=self.service_investment.review(w,f,budget,reserve.max(self.expansion_funding.reserve(w)),id,deadline) else{return Ok(None);};
        self.production.accept(d,w).map(Some)
    }
    pub fn investment_step(&mut self,w:&World,f:&super::investment::CapacityFrame,
        reserve:i32,id:DecisionId,deadline:Tick)->Result<Option<DecisionId>,OrderError>{
        self.investment.observe(w,f);
        if reserve<0{return Ok(None);}
        if self.production.has_open_order(){return Ok(None);}
        let Some(budget)=self.production.available_budget(w) else{return Ok(None);};
        let Some(d)=self.investment.review(w,f,budget,reserve.max(self.expansion_funding.reserve(w)),id,deadline) else{return Ok(None);};
        self.production.accept(d,w).map(Some)
    }
    pub fn production(&self, id: DecisionId) -> Option<&ProductionOrder> { self.production.get(id) }
    pub fn resume_production(&mut self, id: DecisionId, world: &World) -> Result<(), OrderError> {
        self.production.resume(id, world)
    }
    pub fn cancel_production(&mut self, id: DecisionId) { self.production.cancel(id, &mut self.l2); }
    pub fn assemble_produced_team(&mut self, source: DecisionId, members: BTreeSet<ActorId>,
        world: &World) -> Result<TeamId, TeamError> {
        if members.iter().any(|&a|self.ability_reserved(a)){return Err(TeamError::NotDelivered);}
        let delivered = &self.production.get(source).ok_or(TeamError::NotDelivered)?.delivered;
        self.teams.assemble(source, members, delivered, world, &self.l2)
    }
    pub fn team(&self, id: TeamId) -> Option<&Team> { self.teams.get(id) }
    pub fn assign_team(&mut self, id: TeamId, goals: BTreeMap<ActorId, Goal>,
        deadline: Tick, no_progress_limit: Tick, world: &World)
        -> Result<Vec<TaskId>, TeamError> {
        // The transport book owns unresolved service independently of team tasks.
        if goals.keys().any(|&a|self.ability_reserved(a)){return Err(TeamError::NotDelivered);}
        let ids=self.teams.assign(id, goals, deadline, no_progress_limit, world, &mut self.l2)?;
        self.remember_micro(world,&ids);
        Ok(ids)
    }
    pub fn detach_team_member(&mut self, id: TeamId, actor: ActorId) {
        self.teams.detach(id, actor, &mut self.l2);
    }
    /// Explicit L1 renewal of the same paused force task. The deadline is a
    /// new authorized budget, not an automatic extension by the scheduler.
    pub fn resume_task(&mut self,id:TaskId,deadline:Tick,world:&World)->Result<u64,PlanError> {
        if self.chronos.active().any(|op|op.has_task(id))
            || self.shield_ops.values().any(|op|op.id==id||op.assignments.values().any(|&t|t==id))
            || self.raid_ops.values().any(|op|op.id==id||op.assignments.values().any(|&t|t==id))
            || self.joint_captures.values().any(|j|j.tasks().any(|t|t==id))
            || self.ordinary_fronts.values().any(|f| f.assignments.values().any(|task| *task==id))
            || self.remote_recovery.keys().any(|yard| self.recoveries.get(yard).is_some_and(|r| r.task==id)) {
            return Err(PlanError::NoCandidate);
        }
        let task=self.l2.task(id).ok_or(PlanError::Assign(AssignError::NotPaused))?;
        let actor=task.spec.actor;
        if (self.native_required_tasks.contains(&id)&&super::native_orders::current(world,actor).is_none())
            ||(self.micro_required_tasks.contains(&id)&&!world.micro.contains_key(&actor))
            ||(self.special_tasks.contains(&id)&&!super::special::admitted(world,actor)){return Err(PlanError::NoCandidate);}
        if task.state!=TaskState::Paused || task.spec.domain!=Domain::Forces
            || matches!(&task.spec.goal,Goal::Guard{..}|Goal::Produce{..}|Goal::Ride{..}|Goal::Carry{..}) {
            return Err(PlanError::Assign(AssignError::NotPaused));
        }
        if let Some(team)=self.teams.owner(actor) {
            if self.teams.get(team).and_then(|t|t.assignments.get(&actor))!=Some(&id) {
                return Err(PlanError::Assign(AssignError::InvalidReplacement));
            }
        }
        if self.ability_reserved(actor)||self.transit.reserved(actor) || self.production.pending_on(actor) || (self.production.is_delivered(actor) && !world.production.handoff_ready.contains(&actor)) {
            return Err(PlanError::NoCandidate);
        }
        if l0::task_candidates(world,&task.spec.goal,&[actor]).is_empty() {
            return Err(PlanError::NoCandidate);
        }
        let replacements=guard::replacement(&self.l2,actor);
        self.l2.resume(id,deadline,&replacements,&world.authority,world.tick).map_err(PlanError::Assign)
    }
    pub fn cancel_task(&mut self,id:TaskId) {
        if self.chronos.cancel_task(id,&mut self.l2){return;}
        let joint=self.joint_captures.values().find(|j|j.tasks().any(|t|t==id)).map(|j|j.capture);
        let raid=self.raid_ops.values().find(|op|op.id==id||op.assignments.values().any(|&t|t==id)).map(|op|op.id);
        let shield=self.shield_ops.values().find(|op|op.id==id||op.assignments.values().any(|&t|t==id)).map(|op|op.id);
        if let Some(root)=shield{self.cancel_shield(root);}
        else if let Some(root)=joint{self.cancel_joint_capture(root);}
        else if let Some(root)=raid{self.cancel_raid(root);}else{self.l2.cancel(id);}
    }
    fn ensure_guards(&mut self,world:&World) {
        let abilities=&self.abilities;
        let chronos=&self.chronos;
        let production=&self.production;
        let transit=&self.transit;
        let captures=&self.captures;
        let recoveries=&self.recoveries;
        let deployments=&self.deployments;
        guard::assign_idle(&mut self.l2,world,|actor|!abilities.reserved(actor) && !chronos.reserved(actor) && !deployments.get(&actor).is_some_and(|(_,d)|!matches!(d.phase,super::expansion::DeploymentPhase::Completed(_))) && !recoveries.values().any(|r|r.stage!=super::recovery::RecoveryStage::Completed&&(r.yard==actor||r.successor==Some(actor))) && !captures.reserved(actor) && !transit.reserved(actor) && !super::transport::service_blocked(world,actor) && !super::mining::service_blocked(world,actor)
            && !production.pending_on(actor) && (!production.is_delivered(actor)
            || world.production.handoff_ready.contains(&actor)));
    }
    pub fn cancel_all(&mut self) {
        for r in self.recoveries.values_mut(){if r.stage!=super::recovery::RecoveryStage::Completed{r.stage=super::recovery::RecoveryStage::Paused;}}
        self.abilities.abandon_waiting();
        self.lifecycle.reset_strategy();
        self.chronos.cancel_all(&mut self.l2);
        self.maritime_searches.clear();
        self.ordinary_fronts.clear();
        self.asset_capture_tasks.clear();
        self.joint_captures.clear();
        self.combat_marches.clear();
        self.micro_required_tasks.clear();
        self.native_required_tasks.clear();
        self.special_tasks.clear();self.raid_ops.clear();self.shield_ops.clear();self.expansion_funding.reset();self.regional_director.reset();
        self.executor.clear();
        self.teams.clear(&mut self.l2);
        self.production.cancel_all(&mut self.l2);
        for id in self.l2.open_ids() {
            self.l2.cancel(id);
        }
    }
    pub fn command_audit(&self)->Option<FrameAudit>{self.gateway.audit()}
    pub fn last_attempt(&self, id: ActorId) -> Option<&Attempt<Action>> {
        self.gateway.last(id)
    }
    /// The only call chain that reaches L4/host submission.
    /// A render duplicate may revoke authority but cannot emit another order.
    pub fn update(
        &mut self,
        world: &World,
        sink: &mut impl CommandSink<Action>,
        max_attempts: usize,
    ) {
        let scope_current=self.lifecycle.prepare(world);
        let mut filtered;
        let world=if !self.lifecycle.revoked().is_empty(){
            filtered=world.clone();
            filtered.authority.allowed.retain(|(a,_)|!self.lifecycle.revoked().contains(a));
            &filtered
        }else{world};
        let max_attempts=if scope_current{max_attempts}else{0};
        self.l2.reconcile_authority(&world.authority, world.tick);
        self.chronos.revoke(world,&mut self.l2);
        let l2=&self.l2;
        self.asset_capture_tasks.retain(|id| l2.task(*id).is_some_and(|t| !t.state.terminal()));
        self.combat_marches.retain(|id|l2.task(*id).is_some_and(|t|!t.state.terminal()));
        self.micro_required_tasks.retain(|id|l2.task(*id).is_some_and(|t|!t.state.terminal()));
        self.native_required_tasks.retain(|id|l2.task(*id).is_some_and(|t|!t.state.terminal()));
        self.special_tasks.retain(|id|l2.task(*id).is_some_and(|t|!t.state.terminal()));
        if self.last_tick.is_some_and(|t| world.tick < t) {
            self.maritime=Default::default();
            self.cancel_all();
            return;
        }
        self.reconcile_transport(world);
        self.reconcile_recoveries(world);
        self.production.reconcile(world, &mut self.l2);
        self.regional_director.reconcile(world,&self.production);
        self.teams.reconcile(world, &mut self.l2);
        self.actors.reconcile(world);
        self.actors.release_inactive(&self.l2);
        self.executor.reconcile(&self.l2);
        if self.last_tick == Some(world.tick) {
            let dead:Vec<_>=self.joint_captures.values().filter(|j|!self.joint_root_live(world,j.capture)
                ||j.screens.iter().any(|&s|!self.joint_live(world,s))
                ||j.clearance.is_some_and(|id|!self.l2.task(id).is_some_and(|t|t.grant_epoch==world.authority.epoch
                    &&world.authority.permits(t.spec.actor,Domain::Forces)
                    &&(t.state==TaskState::Satisfied||self.joint_live(world,id)))))
                .map(|j|j.capture).collect();
            for id in dead{self.cancel_joint_capture(id);}
            return;
        }
        self.last_tick = Some(world.tick);
        self.gateway.begin_frame(world.tick);
        if scope_current{self.review_assist(world);}
        if let Some(f)=world.maritime.as_ref(){self.maritime.observe(world.tick,f);}
        let mut remaining = max_attempts;
        let active=self.l2.active_ids();self.remember_micro(world,&active);
        let protected_area=self.area_protected(world);
        let shields_ready=self.shield_launches(world);
        self.abilities.drive(world,world.abilities.as_ref(),&mut self.l2,&mut self.gateway,sink,&mut remaining,
            &protected_area,&shields_ready);
        let chrono_permitted=self.chrono_permitted(world);
        self.chronos.drive(world,&mut self.l2,&mut self.gateway,sink,&mut remaining,&chrono_permitted,
            &self.micro_required_tasks,&self.native_required_tasks);
        let mut excluded=self.abilities.reserved_sources();excluded.extend(self.chronos.reserved_actors());
        self.production.drive(world, &mut self.l2, &mut self.gateway, sink, &mut remaining,&excluded);
        self.drive_deployments(world,sink,&mut remaining);
        let ids=self.l2.active_ids();
        self.remember_micro(world,&ids);
        let (ordinary_managed, ordinary_allowed) = self.review_ordinary(world);
        let (joint_managed,joint_allowed)=self.review_joint(world);
        let (raid_managed,raid_allowed)=self.review_raids(world);
        let (shield_managed,shield_allowed)=self.review_shields(world);
        if scope_current{self.ensure_guards(world);}
        for id in self.l2.active_ids() {
            self.reconcile_transport(world);
            if !self.l2.task(id).is_some_and(|t|t.state.active()){continue;}
            let task = self.l2.task(id).expect("active task").clone();
            if matches!(&task.spec.goal, Goal::Launch { .. }|Goal::Produce { .. }) || self.chronos.reserved(task.spec.actor) { continue; }
            let deployment=self.deployments.get(&task.spec.actor).filter(|(t,_)|*t==id);
            if deployment.is_some_and(|(_,d)|d.phase!=super::expansion::DeploymentPhase::Travelling){continue;}
            if ordinary_managed.contains(&id) && !ordinary_allowed.contains(&id) { continue; }
            let remote_ok = self.remote_recovery_admitted(world,id);
            if joint_managed.contains(&id) && !joint_allowed.contains(&id) { continue; }
            if raid_managed.contains(&id)&&!raid_allowed.contains(&id){continue;}
            if shield_managed.contains_key(&id)&&!shield_allowed.contains(&id){continue;}
            if !ordinary_managed.contains(&id) && !joint_managed.contains(&id)&&!raid_managed.contains(&id)&&!shield_managed.contains_key(&id) {
                let mut evidence=observe_goal(&task,world);
                if !remote_ok { evidence=Evidence::Unknown; }
                if let Some(&search_cell)=self.maritime_searches.get(&id) {
                    evidence=l0::naval::search_task_evidence(
                        world.tick,search_cell,world.maritime.as_ref(),evidence);
                }
                if deployment.is_some()&&evidence==Evidence::Satisfied{evidence=Evidence::Pending;}
                if matches!(&task.spec.goal,Goal::Ride{..}|Goal::Carry{..}) && self.transit.blocked(task.spec.actor){evidence=Evidence::Unknown;}
                if self.captures.reserved(task.spec.actor){evidence=Evidence::Unknown;}
                if self.recoveries.values().any(|r|r.task==id&&r.stage==super::recovery::RecoveryStage::Returning)
                    && !super::recovery::owned(world,task.spec.actor){evidence=Evidence::Unknown;}
                let progressed=self.actors.observed_progress_scoped(&task,world,self.micro_required_tasks.contains(&id));
                if evidence==Evidence::Pending && progressed {
                    evidence=Evidence::Progress;
                }
                self.l2.observe_revision(id,task.revision,evidence,world.tick);
            }
            if self.l2.task(id).is_none_or(|t| !t.state.active()) {
                continue;
            }
            let task = self.l2.task(id).expect("active task after observation").clone();
            if self.ability_reserved(task.spec.actor)||self.production.pending_on(task.spec.actor) || (self.production.is_delivered(task.spec.actor)
                && !world.production.handoff_ready.contains(&task.spec.actor)) {
                self.l2.blocked(id);
                continue;
            }
            if !matches!(&task.spec.goal,Goal::Harvest{..})
                && super::mining::service_blocked(world,task.spec.actor) {
                self.l2.blocked(id);
                continue;
            }
            if !matches!(&task.spec.goal,Goal::Ride{..}|Goal::Carry{..})
                && super::transport::service_blocked(world,task.spec.actor){
                self.l2.blocked(id);continue;
            }
            if self.transit.blocked(task.spec.actor) || (self.transit.reserved(task.spec.actor)
                && !matches!(&task.spec.goal,Goal::Ride{..}|Goal::Carry{..})){self.l2.blocked(id);continue;}
            if self.captures.reserved(task.spec.actor) || matches!(&task.spec.goal,Goal::Capture{target} if self.captures.reserved(*target)){self.l2.blocked(id);continue;}
            if self.recovery_reserved(task.spec.actor)&&!self.deployments.get(&task.spec.actor).is_some_and(|(t,d)|*t==id&&d.phase==super::expansion::DeploymentPhase::Travelling)&&!self.recoveries.values().any(|r|r.task==id
                && ((r.stage==super::recovery::RecoveryStage::Packing&&r.attempt.is_none())
                    ||r.stage==super::recovery::RecoveryStage::Returning)){self.l2.blocked(id);continue;}
            if self.recoveries.values().any(|r|r.task==id&&r.stage==super::recovery::RecoveryStage::Capturing
                &&r.clearance.is_some_and(|c|!self.l2.task(c).is_some_and(|t|t.state==TaskState::Satisfied)
                    ||super::breach::evidence(world,r.yard)!=Evidence::Satisfied)){
                self.l2.blocked(id);continue;
            }
            if self.recoveries.values().any(|r|r.task==id
                && matches!(r.stage,super::recovery::RecoveryStage::Capturing|super::recovery::RecoveryStage::Packing)
                && r.screens.iter().any(|&s|!self.l2.task(s).is_some_and(|t|t.state.active()
                    &&super::screen::ready(world,t.spec.actor,r.yard)))){
                self.l2.blocked(id);continue;
            }
            if self.asset_capture_tasks.contains(&id) {
                if !matches!(&task.spec.goal, Goal::Capture { target }
                    if l0::asset_policy::admitted(world,task.spec.actor,*target)) {
                    self.l2.blocked(id); continue;
                }
            }
            if !remote_ok { self.l2.blocked(id); continue; }
            // Filter protected prizes before ranking, not just after a
            // selected target monopolizes the actor. Final gate below remains.
            let march=self.combat_marches.contains(&id);
            let special=self.special_tasks.contains(&id);
            let excluded:BTreeSet<_>=if march||special||matches!(&task.spec.goal,Goal::Attack{..}|Goal::Guard{..}|Goal::Escort{..}|Goal::Screen{..}){
                super::combat::CombatFrame::current(world)
                    .and_then(|f|f.actors.get(&task.spec.actor)).into_iter()
                    .flat_map(|a|a.contacts.keys().copied()).filter(|&t|self.ordinary_target_reserved(t)).collect()
            }else{BTreeSet::new()};
            self.remember_micro(world,&[id]);
            let strict=self.micro_required_tasks.contains(&id)||march;
            let shield_key=shield_managed.get(&id).copied();
            let output=if let (Some(key),Goal::Reach{cell,xy})=(shield_key,&task.spec.goal){
                self.actors.step_shield_return(&task,world,key,*cell,*xy)
            }else{self.actors.step_scoped(&task,world,march,strict,special,&excluded)};
            match output {
                ActorOutput::Need(_) => self.l2.blocked(id),
                ActorOutput::Wait => {}
                ActorOutput::Step(intent) => {
                    let choice = match self.executor.select(&task,&intent,world,self.gateway.last(task.spec.actor),march,strict,special) {
                        Ok(choice) => choice,
                        Err(_) => { self.l2.blocked(id); continue; }
                    };
                    let Some(action)=choice.action.clone() else {continue;};
                    if let LocalIntent::Crush{target,..}=&intent{
                        if self.ordinary_target_reserved(*target){self.l2.blocked(id);continue;}
                    }
                    if let Some(key)=shield_key{
                        let valid=match (&task.spec.goal,&action){
                            (Goal::Attack{target:t,..},Action::Attack{target})=>t==target&&*target==key.target
                                &&super::shield_ops::current(world,key).and_then(|f|f.members.get(&task.spec.actor))
                                    .and_then(|m|m.protection.known()).is_some_and(|&r|r>0),
                            (Goal::Reach{cell,xy},Action::Move{to,mode:Mode::Native}) if cell==to=>
                                u16::try_from(xy.0).ok().zip(u16::try_from(xy.1).ok()).is_some_and(|xy|
                                    super::shield_ops::retreat_admitted(world,key,task.spec.actor,super::shield_ops::Home{cell:*cell,xy})),
                            _=>false,
                        };
                        if !valid{self.l2.blocked(id);continue;}
                    }
                    if raid_managed.contains(&id){
                        let valid=match (&task.spec.goal,&action){
                            (Goal::Attack{target:t,..},Action::Attack{target}) if t==target
                                =>super::raid::pursuit(world,task.spec.actor,*target)==super::raid::Review::Safe,
                            (Goal::Reach{cell,xy},Action::Move{to,mode:Mode::Native}) if cell==to
                                =>u16::try_from(xy.0).ok().zip(u16::try_from(xy.1).ok()).is_some_and(|p|
                                    super::raid::retreat_admitted(world,task.spec.actor,*to,p)),
                            _=>false,
                        };
                        if !valid{self.l2.blocked(id);continue;}
                    }
                    if let Action::Attack{target}=&action {
                        let key=Resource::Shared(format!("ra2:capture:{}:{}:{}",target.session,target.native,target.incarnation));
                        if self.recovery_reserved(*target)||self.captures.reserved(*target)||self.l2.holder(&key).is_some(){self.l2.blocked(id);continue;}
                    }
                    if self.native_required_tasks.contains(&id){
                        if let (Goal::Reach{cell,xy},Action::Move{to,mode:Mode::Native})=(&task.spec.goal,&action){
                            if cell==to&&!super::native_orders::current(world,task.spec.actor)
                                .and_then(|f|f.cells.get(cell)).is_some_and(|p|
                                    (i32::from(p.xy.0),i32::from(p.xy.1))==*xy){
                                self.l2.blocked(id);continue;
                            }
                        }
                    }
                    match super::native_orders::check(world,task.spec.actor,&action,self.native_required_tasks.contains(&id)){
                        super::native_orders::Gate::Allow=>{},
                        super::native_orders::Gate::Wait=>continue,
                        super::native_orders::Gate::Blocked=>{self.l2.blocked(id);continue;}
                    }
                    if remaining == 0 {
                        continue;
                    }
                    let p = Proposal {
                        task: id,
                        revision:task.revision,
                        actor: task.spec.actor,
                        domain: task.spec.domain,
                        action,
                    };
                    // Retry only an idempotent attack whose previous native
                    // target is positively observed to be gone/replaced. A
                    // missing fact or mere elapsed time is not sufficient.
                    let retry=match &p.action {
                        Action::Attack{target}=>self.gateway.last(p.actor).is_some_and(|last|
                            last.task==p.task && last.revision==p.revision && last.action==p.action
                            && world.tick.saturating_sub(last.tick)>=45)
                            && (super::combat::CombatFrame::current(world).and_then(|f|f.actors.get(&p.actor))
                                .and_then(|a|a.native_target.known()).is_some_and(|current|*current!=Some(*target))
                                ||super::micro::native_attack_lost(world,p.actor)),
                        Action::Move{to,mode:Mode::Native} if self.native_required_tasks.contains(&id)
                            =>self.gateway.last(p.actor).is_some_and(|last|last.task==p.task
                                &&last.revision==p.revision&&last.action==p.action&&world.tick.saturating_sub(last.tick)>=45)
                                &&super::native_orders::native_move_lost(world,p.actor,*to),
                        Action::Move{to,mode:Mode::Native} if special
                            =>self.gateway.last(p.actor).is_some_and(|last|last.task==p.task
                                &&last.revision==p.revision&&last.action==p.action&&world.tick.saturating_sub(last.tick)>=45)
                                &&super::special::native_move_lost(world,p.actor,*to),
                        Action::Move{to,mode:Mode::Native} if shield_key.is_some()
                            =>self.gateway.last(p.actor).is_some_and(|last|last.task==p.task
                                &&last.revision==p.revision&&last.action==p.action&&world.tick.saturating_sub(last.tick)>=45)
                                &&matches!(&task.spec.goal,Goal::Reach{cell,xy} if cell==to
                                    &&u16::try_from(xy.0).ok().zip(u16::try_from(xy.1).ok()).is_some_and(|xy|
                                    super::shield_ops::native_move_lost(world,shield_key.unwrap(),p.actor,super::shield_ops::Home{cell:*cell,xy}))),
                        Action::Move{to,mode:Mode::Native} if raid_managed.contains(&id)&&matches!(&task.spec.goal,Goal::Reach{cell,..} if cell==to)
                            =>self.gateway.last(p.actor).is_some_and(|last|last.task==p.task
                                &&last.revision==p.revision&&last.action==p.action&&world.tick.saturating_sub(last.tick)>=45)
                                &&super::raid::retreat_native_lost(world,p.actor,*to),
                        Action::Move{to,mode:Mode::Native} if march&&matches!(&task.spec.goal,Goal::Reach{cell,..} if cell==to)
                            =>self.gateway.last(p.actor).is_some_and(|last|last.task==p.task
                                &&last.revision==p.revision&&last.action==p.action&&world.tick.saturating_sub(last.tick)>=45)
                                &&super::micro::native_move_lost(world,p.actor,*to),
                        Action::Harvest{..}|Action::ReturnOre{..}=>self.gateway.last(p.actor).is_some_and(|last|
                            last.task==p.task && last.revision==p.revision && last.action==p.action
                            && world.tick.saturating_sub(last.tick)>=45)
                            && super::mining::MiningFrame::current(world).and_then(|f|f.miners.get(&p.actor))
                                .is_some_and(|m|m.phase.known()==Some(&super::mining::MiningPhase::Idle)),
                        _=>false,
                    };
                    let pack_attempt=if p.action==Action::Pack{Some(super::recovery::PackAttempt{yard:p.actor,task:id,revision:p.revision,tick:world.tick})}else{None};
                    let capture_attempt=match &p.action{
                        Action::Capture{target}=>Some(super::capture::CaptureAttempt{actor:p.actor,target:*target,task:id,revision:p.revision,tick:world.tick}),
                        _=>None,
                    };
                    let transit_attempt=match (&task.spec.goal,&p.action){
                        (Goal::Ride{carrier,destination},Action::Board{..})=>Some(super::transport::TransitAttempt{
                            passenger:p.actor,carrier:*carrier,destination:*destination,task:id,revision:p.revision,tick:world.tick,unloading:false}),
                        (Goal::Carry{passenger,destination},Action::Unload{..})=>Some(super::transport::TransitAttempt{
                            passenger:*passenger,carrier:p.actor,destination:*destination,task:id,revision:p.revision,tick:world.tick,unloading:true}),
                        _=>None,
                    };
                    let submitted=if retry {
                        self.gateway.retry_idempotent(&self.l2,&world.authority,world.tick,p,sink)
                    } else {
                        self.gateway.submit(&self.l2,&world.authority,world.tick,p,sink)
                    };
                    if matches!(submitted,Submit::Submitted|Submit::Rejected){
                        if let Some(a)=transit_attempt{self.transit.record(a);}
                        if let Some(a)=capture_attempt{self.captures.record(a);}
                        if let Some(a)=pack_attempt{if let Some(r)=self.recoveries.get_mut(&a.yard){r.attempt=Some(a);}}
                    }
                    match submitted {
                        Submit::Submitted => {
                            remaining -= 1;
                            self.executor.note_attempt(task.spec.actor,&choice,true);
                        }
                        Submit::Rejected => {
                            remaining -= 1;
                            self.executor.note_attempt(task.spec.actor,&choice,false);
                            self.l2.blocked(id);
                        }
                        Submit::Denied => self.l2.blocked(id),
                        Submit::Duplicate => {
                            if self
                                .gateway
                                .last(task.spec.actor)
                                .is_some_and(|a| !a.submitted)
                            {
                                self.l2.blocked(id);
                            }
                        }
                        Submit::Deferred => {}
                    }
                }
            }
        }
        self.maritime_searches.retain(|id,_|self.l2.task(*id).is_some_and(|t|t.state.active()));
        self.actors.release_inactive(&self.l2);
        self.executor.reconcile(&self.l2);
        self.ensure_guards(world);
    }
}
