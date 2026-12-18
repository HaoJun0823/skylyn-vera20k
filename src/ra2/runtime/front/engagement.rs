//! Exclusive Bot L3: consume the L1 formation/defence/recon board,
//! with L2 actor ownership and bounded reversible recovery. Gateway
//! alone submits. No action is generated from stale/absent target evidence.
use super::{Front, Point, Unit, rotation::Post, formation::{Board,Duty,Target},
    tactical::{Maneuver, Mission, NativeIntent, Victim}};
use crate::core::*;
use crate::ra2::{l0::{advance_policy::rotation_due,
    tactical::gun_exposure}};
use crate::ra2::runtime::{HostSnapshot, Order, Report, Runtime};
use std::collections::{BTreeMap, BTreeSet};

const ATTEMPT_GRACE: Tick = 90;
const RETRY_TERM: Tick = 60;
const ENGAGE_DEADLINE: Tick = 900;
const MOVE_DEADLINE: Tick = 360;

#[derive(Clone, Copy)]
struct Lease {
    task: TaskId,
    revision: u64,
    command: Order,
    ty: i64,
    sent: Tick,
    post: Option<Post>,
    confirmed: bool,
    /// Actual relay activity only, not a damage/kill receipt.
    reload_sample: Option<(Tick, bool, bool)>,
}
impl Lease {
    fn victim(self) -> Option<Victim> {
        match self.command {
            Order::Engage { victim, .. } | Order::CombatMove { victim, .. } => Some(victim),
            _ => None,
        }
    }
    fn native_matches(self, native: NativeIntent) -> bool {
        match self.command {
            Order::Engage { victim, .. } => native.mission == Mission::Attack && native.target == victim.contact.target,
            Order::CombatMove { post, .. } | Order::ReconMove { post, .. } | Order::EvadeGround{post,..} => native.mission == Mission::Move && native.destination == post.cell.0,
            Order::GuardGround{..}=>native.mission==Mission::Idle&&native.target==0&&native.destination==0,
            Order::Scout { cell, .. } => native.mission == Mission::AttackMove && native.destination == cell.0,
            _ => false,
        }
    }
}
/// A recently confirmed, now released reversible movement. This is not a
/// lease. Only the exact ongoing native intent may be redirected via a
/// fresh L2 claim, current geometry, and a different witnessed post.
#[derive(Clone,Copy)]
struct Recovery { lease:Lease,until:Tick }
#[derive(Default)]
pub(super) struct State {
    active: BTreeMap<ActorId, Lease>,
    cooldown: BTreeMap<ActorId, Tick>,
    history: BTreeMap<ActorId, (i64, Tick, u16)>,
    resting: BTreeSet<ActorId>,
    seen: BTreeMap<Point, Tick>,
    board:Board,
    blocked_posts:BTreeMap<(ActorId,crate::ra2::CellKey),Tick>,
    recovery:BTreeMap<ActorId,Recovery>,
}
impl State {
    fn remember_stall(&mut self,id:ActorId,lease:Lease,now:Tick,allow_guard:bool){
        if !lease.confirmed{return;}
        if let Some(post)=lease.post{
            self.blocked_posts.insert((id,post.cell),now.saturating_add(900));
        }
        if matches!(lease.command,Order::CombatMove{style:Maneuver::Close|Maneuver::Muster{..}|Maneuver::Support{..},..}
            |Order::ReconMove{..}|Order::EvadeGround{..})||allow_guard&&matches!(lease.command,Order::Engage{..}){
            self.recovery.insert(id,Recovery{lease,until:now.saturating_add(240)});
        }
    }
}
fn dist(a: Point, b: Point) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}

impl Runtime {
    /// Read-only scheduling hint for the host's bounded round-robin review.
    /// A listed actor has no new command authority without a live L2 lease.
    pub fn combat_priority(&self) -> Vec<ActorId> {
        let state=&self.director.engagement;
        state.active.keys().chain(state.resting.iter()).chain(state.recovery.keys())
            .copied().chain(state.board.scout_actors())
            .collect::<BTreeSet<_>>().into_iter().collect()
    }
    pub fn combat_objectives(&self)->Vec<(ActorId,i64)>{
        self.director.engagement.board.objective_hints()
    }
    pub fn combat_recon_goals(&self)->Vec<Post>{
        self.director.engagement.board.scout_hints()
    }

    pub(super) fn respond_bot(&mut self, f: &HostSnapshot, front: &Front,
        available: bool, sink: &mut impl CommandSink<Order>) -> Report
    {
        let now = f.now;
        let session = self.session;
        let focus=self.theater_focus(f.now);
        let mut campaign=self.campaign_directive(f.now);
        let mut protected=self.specialist_targets().into_iter().map(|t|t.raw).collect::<BTreeSet<_>>();
        protected.extend(self.group_sites().into_iter().map(|s|s.raw));
        protected.extend(front.contacts.iter().filter(|c|self.l2.holder(&Resource::Shared(format!("specialist.target:{}",c.target))).is_some()).map(|c|c.target));
        if let Some(d)=&mut campaign{
            d.targets.retain(|(raw,_)|!protected.contains(raw));
            if d.targets.is_empty(){d.mode=crate::ra2::runtime::campaign::Mode::Hold;}
        }
        let ground=f.aux_production.ground_ops.as_ref().filter(|g|g.at==now&&f.stamp.tick==now&&f.own_pages>0);
        let shared_sight=self.long_game_recent(now);
        let peer_claims=self.long_game_land_peers(now);
        let state = &mut self.director.engagement;
        state.board.shared_recon(shared_sight,peer_claims);
        let owned = |u: &Unit| u.id.session == session
            && f.own_types.contains(&(u.id, u.ty)) && f.auth.permits(u.id, Domain::Forces);
        state.cooldown.retain(|_, until| now < *until);
        state.seen.retain(|_, until| now < *until);
        state.blocked_posts.retain(|_,until|now<*until);
        state.recovery.retain(|id,r|now<r.until&&front.units.iter().any(|u|
            u.id==*id&&u.ty==r.lease.ty&&owned(u)&&u.native.is_some_and(|n|r.lease.native_matches(n))));
        state.history.retain(|id, _| front.units.iter().any(|u| u.id == *id && owned(u)));
        state.resting.retain(|id| front.units.iter().any(|u| u.id == *id && owned(u)));

        // Reconcile prior actor leases against current native intent, even
        // on frames where no new tactical proposal is affordable/available.
        let mut observed = false;
        let previous = std::mem::take(&mut state.active);
        for (id, mut lease) in previous {
            let Some(u) = front.units.iter().find(|u| u.id == id && u.ty == lease.ty && owned(u)) else {
                self.l2.cancel(lease.task);
                continue;
            };
            if !self.l2.permits_revision(lease.task, lease.revision, id, Domain::Forces, &f.auth, now) {
                // Expiry of our exact confirmed moving lease can retain a
                // short recovery hint. Authority loss, replacement or a
                // foreign mission cannot.
                if self.l2.task(lease.task).is_some_and(|t|t.revision==lease.revision
                    &&t.state.active()&&now>=t.spec.deadline)
                    &&self.l2.holder(&Resource::Actor(id))==Some(lease.task)
                    &&u.native.is_some_and(|n|lease.native_matches(n)){
                    state.remember_stall(id,lease,now,ground.and_then(|g|g.actor(id,lease.ty)).is_some());
                }
                self.l2.cancel(lease.task);
                state.cooldown.insert(id, now.saturating_add(RETRY_TERM));
                continue;
            }
            let victim_visible=lease.victim().is_none_or(|v|
                front.contacts.iter().any(|c|c.target==v.contact.target&&c.ty==v.ty&&c.hp>0));
            let victim_verified=victim_visible;
            // An unseen enemy is unknown, not defeated. A retreat can
            // finish at its observed post even if the enemy leaves sight.
            let needs_victim = matches!(lease.command, Order::Engage { .. }
                | Order::CombatMove { style: Maneuver::Close | Maneuver::Kite | Maneuver::Muster{..} | Maneuver::Support{..}, .. });
            let matched = u.native.is_some_and(|n| lease.native_matches(n));
            let guard_reached=matches!(lease.command,Order::GuardGround{..})&&now>lease.sent
                &&ground.and_then(|g|g.actor(id,lease.ty)).is_some_and(|a|
                    a.mission==crate::ra2::runtime::ground_ops::Intent::Guard&&a.idle()
                    &&matches!(lease.command,Order::GuardGround{at,..} if at==a.at.cell));
            let reached = guard_reached||lease.post.is_some_and(|p| {
                if matches!(lease.command,Order::EvadeGround{..})&&(f.stamp.tick!=now||f.own_pages==0){return false;}
                let near = if matches!(lease.command, Order::Scout { .. }) { dist(u.xy, p.xy) <= 4 }
                    else { u.cell == p.cell };
                near && now > lease.sent && u.native.is_some_and(|n|
                    (n.destination == 0 || n.destination == p.cell.0)
                        && (n.mission == Mission::Idle || lease.native_matches(n)))
            });
            if reached {
                self.gateway.observe_reversible(id, lease.task, lease.revision, &lease.command, now);
                self.l2.observe_revision(lease.task, lease.revision, Evidence::Satisfied, now);
                if matches!(lease.command, Order::Scout { .. }) {
                    if let Some(p) = lease.post { state.seen.insert(p.xy, now.saturating_add(1800)); }
                }
                observed = true;
                continue;
            }
            let mut evidence = Evidence::Unknown;
            if matched && (!needs_victim || victim_verified) && now > lease.sent
                &&!matches!(lease.command,Order::GuardGround{..}) {
                let first = !lease.confirmed;
                if first {
                    self.gateway.observe_reversible(id, lease.task, lease.revision, &lease.command, now);
                    lease.confirmed = true;
                    observed = true;
                }
                evidence = if let Some(p) = lease.post {
                    Evidence::Remaining(dist(u.xy, p.xy) as u64)
                } else {
                    let mut reloaded = false;
                    if u.tactical.as_ref().is_some_and(|s|s.current(now,u.cell)&&s.single_weapon
                        && lease.victim().is_some_and(|v|s.pairs.iter().any(|p|p.victim.contact.target==v.contact.target&&p.victim.ty==v.ty)))
                        && let Some(n) = u.native
                        && let Some(ready) = n.weapon_ready
                        && let Some(can) = n.can_fire
                    {
                        // This is only activity on the same visible TarCom.
                        // A boolean rearm transition cannot prove a hit.
                        reloaded = lease.reload_sample.is_some_and(|(at, prev, firing)|
                            now > at && now - at <= 60 && prev && firing && !ready);
                        lease.reload_sample = Some((now, ready, can));
                    } else { lease.reload_sample = None; }
                    if first || reloaded { Evidence::Progress } else { Evidence::Pending }
                };
            } else {
                lease.reload_sample = None;
                if (lease.confirmed && u.native.is_some() && !matched)
                    || now.saturating_sub(lease.sent) >= ATTEMPT_GRACE && (!matched || !victim_visible)
                {
                    // Only our positively confirmed, still exact native intent
                    // can receive a fresh reversible recovery/Guard hint.
                    if matched&&lease.confirmed&&!victim_visible{state.remember_stall(id,lease,now,ground.and_then(|g|g.actor(id,lease.ty)).is_some());}
                    // No command to override an externally changed mission;
                    // no success/kill credit from a lost or refused attempt.
                    self.l2.cancel(lease.task);
                    state.cooldown.insert(id, now.saturating_add(RETRY_TERM));
                    continue;
                }
            }
            self.l2.observe_revision(lease.task, lease.revision, evidence, now);
            if self.l2.task(lease.task).is_some_and(|t| t.state.active()) {
                state.active.insert(id, lease);
            } else {
                if matched&&(!needs_victim||victim_verified)
                    &&self.l2.task(lease.task).is_some_and(|t|t.end==Some(EndReason::NoProgress)||t.end==Some(EndReason::Deadline)){
                    state.remember_stall(id,lease,now,ground.and_then(|g|g.actor(id,lease.ty)).is_some());
                }
                self.l2.cancel(lease.task);
                state.cooldown.insert(id, now.saturating_add(RETRY_TERM));
            }
        }

        let mut injury = BTreeMap::new();
        for u in front.units.iter().filter(|u| owned(u)) {
            let drop = state.history.insert(u.id, (u.ty, now, u.hp))
                .filter(|(ty, at, _)| *ty == u.ty && now > *at && now - *at <= 90)
                .map_or(0, |(_, _, hp)| hp.saturating_sub(u.hp));
            injury.insert(u.id, drop);
            if u.hp <= 600 { state.resting.insert(u.id); }
            if state.resting.contains(&u.id) && u.idle && !state.active.contains_key(&u.id)
                && u.tactical.as_ref().filter(|s| s.current(now, u.cell) && s.hazards_complete)
                    .is_some_and(|s| (900..=1000).contains(&u.hp)
                        && gun_exposure(u.xy, &s.threats()).covered == 0
                        && s.pairs.iter().all(|p| p.incoming != super::tactical::Incoming::Unknown))
            {
                state.resting.remove(&u.id);
            }
        }
        if !available { return if observed { Report::Observed } else { Report::Waiting }; }

        let eligible:BTreeSet<_>=front.units.iter().filter(|u|owned(u)&&u.interruptible&&u.hp>600
            &&!state.resting.contains(&u.id)).map(|u|u.id).collect();
        let free:Vec<_>=front.units.iter().filter(|u|eligible.contains(&u.id)&&u.idle
            &&u.native.is_some_and(|n|n.mission==Mission::Idle)
            &&!state.cooldown.contains_key(&u.id)&&self.l2.holder(&Resource::Actor(u.id)).is_none()).collect();
        let movable:Vec<_>=front.units.iter().filter(|u|eligible.contains(&u.id)
            &&!state.cooldown.contains_key(&u.id)&& (free.iter().any(|f|f.id==u.id)
                ||state.active.get(&u.id).is_some_and(|l|l.confirmed&&l.post.is_some()
                    &&!matches!(l.command,Order::CombatMove{style:Maneuver::Retreat,..})
                    &&u.native.is_some_and(|n|l.native_matches(n))
                    &&self.l2.holder(&Resource::Actor(u.id))==Some(l.task))
                ||state.recovery.contains_key(&u.id)&&self.l2.holder(&Resource::Actor(u.id)).is_none())).collect();
        let mut engaged:BTreeMap<Target,usize>=BTreeMap::new();
        let mut volley:BTreeMap<Target,u64>=BTreeMap::new();
        for (&id,l) in &state.active{
            if let Order::Engage{victim,..}=l.command{
                let key=Target{handle:victim.contact.target,ty:victim.ty};
                *engaged.entry(key).or_default()+=1;
                if l.confirmed&&let Some(u)=front.units.iter().find(|u|u.id==id)
                    &&let Some(slice)=u.tactical.as_ref().filter(|s|s.current(now,u.cell))
                    &&let Some(p)=slice.pairs.iter().find(|p|p.victim.contact.target==key.handle&&p.victim.ty==key.ty)
                    &&let Some(ring)=p.answer{
                    let q=volley.entry(key).or_default();*q=q.saturating_add(ring.volley);
                }
            }
        }
        state.board.update(front,now,self.strategy.protecting_base(),&free,&movable,&eligible,&engaged,focus,campaign.as_ref());

        // Each proposal remains a single actor-local order. Formation
        // assignments are not leases. Only our confirmed matching lease or
        // exact bounded recovery hint may redirect a moving actor.
        let mut proposals:Vec<((u8,u16,i32,ActorId),&Unit,Order,Option<Post>,Option<TaskId>)>=vec![];
        for u in front.units.iter().filter(|u|owned(u)&&u.interruptible&&!state.cooldown.contains_key(&u.id)){
            let Some(native)=u.native else{continue;};
            let active=state.active.get(&u.id).copied();
            let holder=self.l2.holder(&Resource::Actor(u.id));
            let managed=active.filter(|l| l.confirmed && l.native_matches(native)
                && holder == Some(l.task));
            let recovering=holder.is_none()&&active.is_none()&&state.recovery.get(&u.id)
                .is_some_and(|r|r.lease.ty==u.ty&&r.lease.native_matches(native));
            if holder.is_some()&&managed.is_none()||active.is_some()&&managed.is_none(){continue;}
            let idle=u.idle&&native.mission==Mission::Idle&&holder.is_none();
            if !idle&&managed.is_none()&&!recovering{continue;}
            let post_allowed=|p:Post|{
                !state.blocked_posts.contains_key(&(u.id,p.cell))
                    && !front.units.iter().any(|other|other.id!=u.id&&other.cell==p.cell)
                    && self.l2.holder(&Resource::Shared(format!("combat.post:{}",p.cell.0)))
                        .is_none_or(|old|managed.is_some_and(|l|l.task==old&&l.post!=Some(p)))
            };
            if managed.is_some_and(|l|matches!(l.command,Order::EvadeGround{..}|Order::GuardGround{..})){continue;}
            if let Some((source,post))=ground.filter(|g|g.scene&&front.complete&&g.actor(u.id,u.ty).is_some_and(|a|a.controllable&&!a.deployed&&a.at.cell==u.cell))
                .and_then(|g|g.danger.iter().find(|d|d.actor==u.id&&d.ty==u.ty&&d.origin.cell==u.cell))
                .and_then(|d|d.choose(&post_allowed)).filter(|(c,_)|front.contacts.contains(c)){ 
                proposals.push(((0,u.hp,0,u.id),u,Order::EvadeGround{ty:u.ty,at:u.cell,source,post},
                    Some(post),managed.map(|l|l.task)));
                continue;
            }
            // Last resort only for a genuinely stalled owned native intent,
            // or a sleeping, threat-free home unit. A new Guard is a fresh
            // task, not a claim of kill/arrival or continuation of old orders.
            let guard=ground.filter(|g|g.scene&&front.complete).and_then(|g|g.actor(u.id,u.ty)).filter(|a|
                a.at.cell==u.cell&&a.guardable()&&a.quiet&&(a.mission!=crate::ra2::runtime::ground_ops::Intent::Attack
                    ||native.can_fire==Some(false))
                &&(recovering||idle&&a.mission==crate::ra2::runtime::ground_ops::Intent::Sleep&&a.quiet
                    &&front.bases.iter().any(|&b|dist(b,u.xy)<=6)));
            if let Some(a)=guard{
                // Lowest priority: a legal new attack/step below wins first.
                proposals.push(((9,1000u16.saturating_sub(u.hp),0,u.id),u,
                    Order::GuardGround{ty:u.ty,at:u.cell,before:a.mission,target:a.target,destination:a.destination},
                    None,None));
            }
            if recovering&&native.mission==Mission::Attack{continue;}
            let Some(slice)=u.tactical.as_ref().filter(|s|s.current(now,u.cell))else{continue;};
            let threats=slice.threats();
            let exposed=gun_exposure(u.xy,&threats).covered>0;
            let drop=injury.get(&u.id).copied().unwrap_or(0);
            let focused=drop>=80&&gun_exposure(u.xy,&threats).covered>=2;
            let should_retreat=rotation_due(u.hp,drop,focused,false,exposed);
            if managed.is_some_and(|l|matches!(l.command,Order::CombatMove{style:Maneuver::Retreat,..}|Order::Scout{..})){continue;}
            if should_retreat&&let Some((target,post))=slice.retreat_where(u,&front.bases,&post_allowed)
                && front.contacts.contains(&target.victim.contact){
                proposals.push(((0,u.hp,0,u.id),u,Order::CombatMove{ty:u.ty,at:u.cell,victim:target.victim,post,style:Maneuver::Retreat},Some(post),managed.map(|l|l.task)));
                continue;
            }
            if should_retreat||state.resting.contains(&u.id){continue;}
            if let Some(lease)=managed&&let Order::Engage{victim,..}=lease.command{
                if let Some(pair)=slice.pairs.iter().copied().find(|p|p.victim.contact.target==victim.contact.target&&p.victim.ty==victim.ty)
                    && front.contacts.contains(&pair.victim.contact)
                    && let Some(post)=slice.kite_where(u,pair,&post_allowed){
                    proposals.push(((1,u.hp,0,u.id),u,Order::CombatMove{ty:u.ty,at:u.cell,victim:pair.victim,post,style:Maneuver::Kite},Some(post),Some(lease.task)));
                }
                continue;
            }
            let assignment=state.board.assignments.get(&u.id).copied();
            // Preserve existing native fire. Direct positive local attacks
            // precede movement, with defence/overcommitment/goal ranking.
            if native.target!=0&&(native.can_fire!=Some(false)
                ||!slice.pairs.iter().any(|p|p.victim.contact.target==native.target)){continue;}
            if let Some(pair)=slice.pairs.iter().copied().filter(|p|p.ready(u.xy,native)
                && (!protected.contains(&p.victim.contact.target)||p.shooting_me||Board::local(front,p.victim.contact))
                && front.contacts.contains(&p.victim.contact)).min_by_key(|p|{
                    let key=Target{handle:p.victim.contact.target,ty:p.victim.ty};
                    let over=volley.get(&key).copied().unwrap_or(0)>=(p.hp.max(1) as u64).saturating_mul(1000);
                    let shots=(p.hp.max(1) as u64).saturating_mul(1000).div_ceil(p.answer.map_or(1,|r|r.volley.max(1)));
                    (!Board::local(front,p.victim.contact),!p.shooting_me,over,
                        assignment.is_none_or(|a|a.target!=key),p.victim.contact.building,shots,
                        engaged.get(&key).copied().unwrap_or(0),dist(u.xy,p.victim.contact.xy),p.victim.contact.target)
                }){
                proposals.push(((if Board::local(front,pair.victim.contact){2}else{3},1000u16.saturating_sub(u.hp),dist(u.xy,pair.victim.contact.xy),u.id),
                    u,Order::Engage{ty:u.ty,at:u.cell,victim:pair.victim},None,managed.map(|l|l.task)));
                continue;
            }
            if native.target!=0||front.bases.is_empty(){continue;}
            // A confirmed walking lease may be redirected for a new home
            // defence assignment, never for routine repeated formation steps.
            let redirect=managed.is_some_and(|l|l.post.is_some()&&assignment.is_some_and(|a|
                a.duty==Duty::Defense&&l.victim().is_none_or(|v|v.contact.target!=a.target.handle)));
            if !idle&&!recovering&&!redirect{continue;}
            if let Some(a)=assignment&&let Some(pair)=slice.pairs.iter().copied().find(|p|
                p.victim.contact.target==a.target.handle&&p.victim.ty==a.target.ty)
                && front.contacts.contains(&pair.victim.contact){
                if let Duty::Muster(anchor)=a.duty{
                    if dist(u.xy,anchor)>crate::ra2::l0::ordinary_policy::ASSEMBLY_RADIUS
                        &&let Some(post)=slice.muster_where(u,pair,anchor,&post_allowed){
                        proposals.push(((6,1000u16.saturating_sub(u.hp),dist(u.xy,anchor),u.id),u,
                            Order::CombatMove{ty:u.ty,at:u.cell,victim:pair.victim,post,style:Maneuver::Muster{anchor}},Some(post),managed.map(|l|l.task)));
                    }
                    continue;
                }
                // Prefer a legal rear firing post behind a distinct current
                // screen actor on exactly the same objective.
                let support=front.units.iter().filter(|other|owned(other)&&other.id!=u.id
                    &&state.active.get(&other.id).is_some_and(|l|l.confirmed
                        &&matches!(l.command,Order::Engage{victim,..} if victim.ty==pair.victim.ty&&victim.contact.target==pair.victim.contact.target)
                        &&self.l2.holder(&Resource::Actor(other.id))==Some(l.task)))
                    .filter_map(|other|slice.support_where(u,pair,other,now,&post_allowed).map(|post|(other,post)))
                    .min_by_key(|(other,post)|(dist(other.xy,post.xy),other.id,post.cell));
                if let Some((screen,post))=support{
                    proposals.push(((if a.duty==Duty::Defense{4}else{5},1000u16.saturating_sub(u.hp),dist(u.xy,pair.victim.contact.xy),u.id),u,
                        Order::CombatMove{ty:u.ty,at:u.cell,victim:pair.victim,post,style:Maneuver::Support{screen:screen.id,at:screen.cell}},Some(post),managed.map(|l|l.task)));
                    continue;
                }
                if let Some(post)=slice.approach_where(u,pair,&post_allowed){
                    proposals.push(((if a.duty==Duty::Defense{4}else{7},1000u16.saturating_sub(u.hp),dist(u.xy,pair.victim.contact.xy),u.id),
                        u,Order::CombatMove{ty:u.ty,at:u.cell,victim:pair.victim,post,style:Maneuver::Close},Some(post),managed.map(|l|l.task)));
                    continue;
                }
            }
            if (idle||recovering)&&!state.board.raided&&!self.strategy.protecting_base()
                &&let Some(goal)=state.board.scout_goal(u.id)
                &&!front.scout_seen.contains(&goal.cell)
                &&let Some(post)=slice.safe_step_where(u,goal.xy,&post_allowed){
                proposals.push(((8,1000u16.saturating_sub(u.hp),dist(u.xy,goal.xy),u.id),u,
                    Order::ReconMove{ty:u.ty,at:u.cell,goal,post},Some(post),None));
            }
        }
        proposals.sort_by_key(|p| p.0);
        for (_, u, action, post, replace) in proposals {
            let claims = post.map(|p|Resource::Shared(format!("combat.post:{}", p.cell.0))).into_iter().collect();
            let spec = TaskSpec { actor:u.id, domain:Domain::Forces, goal:action, claims,
                deadline:now.saturating_add(if matches!(action,Order::Engage{..}){ENGAGE_DEADLINE}
                    else if matches!(action,Order::Scout{..}){1800}else{MOVE_DEADLINE}),
                no_progress_limit:if matches!(action,Order::Engage{..}|Order::Scout{..}){300}else{120} };
            let replace = replace.into_iter().collect();
            let Ok(ids) = self.l2.assign_replacing(vec![spec], &replace, &f.auth, now) else { continue; };
            let Some(&task) = ids.first() else { continue; };
            let Some(revision) = self.l2.task(task).map(|t|t.revision) else { self.l2.cancel(task); continue; };
            state.active.remove(&u.id);
            let result = self.gateway.submit(&self.l2,&f.auth,now,Proposal {
                task,revision,actor:u.id,domain:Domain::Forces,action,
            },sink);
            if result == Submit::Submitted {
                state.recovery.remove(&u.id);
                if matches!(action, Order::CombatMove{style:Maneuver::Retreat,..}) {state.resting.insert(u.id);}
                state.active.insert(u.id,Lease{task,revision,command:action,ty:u.ty,sent:now,post,
                    confirmed:false,reload_sample:None});
                return Report::Submitted;
            }
            self.l2.cancel(task);
            state.cooldown.insert(u.id,now.saturating_add(RETRY_TERM));
            // At most one tactical Gateway attempt per callback.
            break;
        }
        if observed { Report::Observed } else { Report::Waiting }
    }
}
