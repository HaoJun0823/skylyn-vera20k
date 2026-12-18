//! Actor-local, current-frame battle facts and reversible decisions.
//! Rules estimates are not a native GetFireError/Engage oracle.
use super::{Contact, Point, Unit, rotation::Post};
use crate::core::{ActorId,Tick};
use crate::ra2::{CellKey, l0::tactical::{Threat, gun_exposure, step_out_where}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mission { Idle, Move, AttackMove, Attack, Other }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeIntent {
    pub mission: Mission,
    /// Exact native TarCom and NavCom; zero is a positively observed absence.
    pub target: i64,
    pub destination: i64,
    pub weapon_ready: Option<bool>,
    pub target_in_range: Option<bool>,
    pub can_fire: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Victim {
    pub contact: Contact,
    pub ty: i64,
}

/// Plain direct weapon estimate with current range modifiers applied. The
/// output remains an authored-rule estimate, not native damage or hit chance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    pub minimum: i32,
    pub maximum: i32,
    pub volley: u64,
    pub rate90: u64,
}
impl Ring {
    /// Use the conservative inner firing envelope of two whole cells.
    /// Exact native TargetInRange, when applicable, is a separate fact.
    pub fn contains(self, from: Point, to: Point) -> bool {
        if self.maximum <= 0 || self.minimum < 0 || self.minimum >= self.maximum
            || self.volley == 0 || self.rate90 == 0 { return false; }
        let dx = i64::from(from.0.abs_diff(to.0));
        let dy = i64::from(from.1.abs_diff(to.1));
        let hi = ((dx + 1).pow(2) + (dy + 1).pow(2)) * 256 * 256;
        let lo = ((dx - 1).max(0).pow(2) + (dy - 1).max(0).pow(2)) * 256 * 256;
        hi <= i64::from(self.maximum).pow(2) && lo >= i64::from(self.minimum).pow(2)
    }
    pub fn threat_reach(self) -> i32 {
        self.maximum.max(0).saturating_add(255) / 256 + 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Incoming {
    Unknown,
    None,
    Direct(Ring),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub victim: Victim,
    pub hp: i64,
    /// None includes unsupported weapon modes; it never grants attack rights.
    pub answer: Option<Ring>,
    pub incoming: Incoming,
    /// Positive native enemy TarCom aimed at this actor.
    pub shooting_me: bool,
}
#[derive(Clone, Debug)]
pub struct Slice {
    pub observed_at: Tick,
    pub origin: CellKey,
    pub single_weapon: bool,
    /// All visible hazards considered; unsupported or truncated rows make
    /// speculative movement unknown, never safe. Fog itself remains unknown.
    pub hazards_complete: bool,
    pub pairs: Vec<Pair>,
    /// Direct static hazards from visible contacts outside the bounded
    /// attack-pair window. Omitted unknowns invalidate hazards_complete.
    pub extra_threats: Vec<Threat>,
    pub posts: Vec<Post>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maneuver {
    Close, Kite, Retreat,
    Muster { anchor: Point },
    Support { screen: ActorId, at: CellKey },
}

impl Pair {
    pub fn ready(self, from: Point, native: NativeIntent) -> bool {
        let Some(ring) = self.answer else { return false; };
        if self.hp <= 0 || native.weapon_ready != Some(true) { return false; }
        if native.target == self.victim.contact.target {
            // Exact TarCom: native negative evidence outranks geometry.
            native.target_in_range == Some(true) && native.can_fire == Some(true)
        } else {
            ring.contains(from, self.victim.contact.xy)
        }
    }
    pub fn threat(self) -> Option<Threat> {
        let Incoming::Direct(ring) = self.incoming else { return None; };
        Some(Threat { entity_id: u64::try_from(self.victim.contact.target).ok()?,
            cell: self.victim.contact.xy, reach: ring.threat_reach(), points: 0 })
    }
}
fn dist(a: Point, b: Point) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}
impl Slice {
    pub fn current(&self, now: Tick, from: CellKey) -> bool {
        self.observed_at == now && self.origin == from
    }
    pub fn pair(&self, victim: Victim) -> Option<&Pair> {
        self.pairs.iter().find(|p| p.victim == victim)
    }
    pub fn threats(&self) -> Vec<Threat> {
        self.pairs.iter().filter_map(|p| p.threat()).chain(self.extra_threats.iter().copied()).collect()
    }
    pub fn complete(&self) -> bool {
        self.hazards_complete && self.pairs.iter().all(|p| p.incoming != Incoming::Unknown)
    }
    pub fn best_ready(&self, unit: &Unit) -> Option<Pair> {
        let native = unit.native?;
        self.pairs.iter().copied().filter(|p| p.ready(unit.xy, native))
            .min_by_key(|p| {
                let ring = p.answer.unwrap_or(Ring { minimum: 0, maximum: 0, volley: 0, rate90: 0 });
                let shots = (p.hp.max(0) as u64).saturating_mul(1000)
                    .div_ceil(ring.volley.max(1));
                (!p.shooting_me, p.victim.contact.building, shots,
                    dist(unit.xy, p.victim.contact.xy), p.victim.contact.target)
            })
    }
    /// A voluntary local approach never moves onto the victim's occupied
    /// cell. Increasing exposure is allowed only for a single comparable
    /// direct opponent and a post already in our conservative firing ring.
    pub fn approach(&self, unit: &Unit, target: Pair) -> Option<Post> {
        self.approach_where(unit,target, |_|true)
    }
    pub fn approach_where(&self, unit: &Unit, target: Pair, mut allowed: impl FnMut(Post)->bool) -> Option<Post> {
        if !self.complete() || unit.hp <= 600 { return None; }
        let ring = target.answer?;
        let enemy = target.victim.contact.xy;
        let threats = self.threats();
        let before = gun_exposure(unit.xy, &threats);
        self.posts.iter().copied().filter(|p| {
            if !allowed(*p) || p.xy == enemy || dist(p.xy, enemy) >= dist(unit.xy, enemy) { return false; }
            let after = gun_exposure(p.xy, &threats);
            if !segment_within(unit.xy,p.xy,&threats,before.covered.max(after.covered)){return false;}
            if after.covered <= before.covered { return true; }
            if after.covered != 1 || !ring.contains(p.xy, enemy) { return false; }
            matches!(target.incoming, Incoming::Direct(other) if ring.rate90 >= other.rate90)
                && threats.iter().filter(|t| dist(t.cell, p.xy) <= t.reach)
                    .all(|t| t.entity_id == target.victim.contact.target as u64)
        }).min_by_key(|p| {
            let after = gun_exposure(p.xy, &threats);
            (!ring.contains(p.xy, enemy), after.covered, dist(p.xy, enemy), p.cell)
        })
    }
    /// The original adjacent exposure-first escape selection, but only
    /// during a positively observed reload of a known ordinary single gun.
    pub fn kite(&self, unit: &Unit, target: Pair) -> Option<Post> {
        self.kite_where(unit,target, |_|true)
    }
    pub fn kite_where(&self, unit: &Unit, target: Pair, mut allowed: impl FnMut(Post)->bool) -> Option<Post> {
        let native = unit.native?;
        let ring = target.answer?;
        if !self.complete() || !self.single_weapon || native.mission != Mission::Attack
            || native.target != target.victim.contact.target || native.target_in_range != Some(true) || native.weapon_ready != Some(false)
            || native.can_fire != Some(false) { return None; }
        let Incoming::Direct(other) = target.incoming else { return None; };
        if ring.maximum <= other.maximum { return None; }
        let threats = self.threats();
        let xy = step_out_where(unit.xy, &threats, Some(target.victim.contact.xy), |p|
            ring.contains(p, target.victim.contact.xy)
                && segment_within(unit.xy,p,&threats,gun_exposure(unit.xy,&threats).covered)
                && self.posts.iter().any(|post| post.xy == p && allowed(*post)))?;
        self.posts.iter().find(|p| p.xy == xy).copied()
    }
    /// Emergency rotation is evidence of reduced observed exposure, not a
    /// claim that the whole path or destination is safe.
    pub fn retreat(&self, unit: &Unit, bases: &[Point]) -> Option<(Pair, Post)> {
        self.retreat_where(unit,bases, |_|true)
    }
    pub fn retreat_where(&self, unit: &Unit, bases: &[Point], mut allowed: impl FnMut(Post)->bool) -> Option<(Pair, Post)> {
        if !self.complete() || bases.is_empty() { return None; }
        let threats = self.threats();
        let current = gun_exposure(unit.xy, &threats);
        if current.covered == 0 { return None; }
        let threat = self.pairs.iter().copied().filter(|p| p.threat()
            .is_some_and(|t| dist(unit.xy, t.cell) <= t.reach))
            .min_by_key(|p| (!p.shooting_me, dist(unit.xy, p.victim.contact.xy), p.victim.contact.target))?;
        let home = |xy| bases.iter().map(|&b| dist(b, xy)).min().unwrap_or(i32::MAX);
        let separation = |xy| threats.iter().map(|t| dist(t.cell, xy)).min().unwrap_or(i32::MAX);
        let post = self.posts.iter().copied().filter(|p|
            allowed(*p) && home(p.xy) < home(unit.xy)
            && segment_within(unit.xy,p.xy,&threats,current.covered)
            && separation(p.xy) > separation(unit.xy)
            && gun_exposure(p.xy, &threats).covered <= current.covered)
            .min_by_key(|p| (gun_exposure(p.xy, &threats).covered,
                std::cmp::Reverse(separation(p.xy)), home(p.xy), p.cell))?;
        Some((threat, post))
    }

    /// A rally is a coordinate intent, not an attack. It must approach the
    /// cohort's anchor without entering a modeled threat envelope.
    pub fn muster_where(&self,unit:&Unit,target:Pair,anchor:Point,mut allowed:impl FnMut(Post)->bool)->Option<Post>{
        if !self.complete()||unit.hp<=600||target.answer.is_none(){return None;}
        self.safe_step_where(unit,anchor,|p|p.xy!=target.victim.contact.xy&&allowed(p))
    }
    /// True screening requires a different, present actor on the same native
    /// target, its current weapon estimate, and legacy screen geometry.
    pub fn support_where(&self,unit:&Unit,target:Pair,screen:&Unit,now:Tick,
        mut allowed:impl FnMut(Post)->bool)->Option<Post>{
        use crate::ra2::l0::advance_policy::{screen_geometry,rear_post};
        if !self.complete()||unit.id==screen.id||unit.hp<=600||screen.hp<=600
            ||!screen.interruptible||screen.native.is_none_or(|n|
                n.mission!=Mission::Attack||n.target!=target.victim.contact.target||n.target_in_range!=Some(true)){
            return None;
        }
        let ring=target.answer?;
        let gun=screen.tactical.as_ref().filter(|s|s.current(now,screen.cell))?.pair(target.victim)?.answer?;
        if ring.maximum<gun.maximum.saturating_add(256)
            || !screen_geometry(unit.xy,screen.xy,target.victim.contact.xy){return None;}
        let enemy=target.victim.contact.xy;
        let threats=self.threats();
        let here=gun_exposure(unit.xy,&threats);
        let ideal=rear_post(screen.xy,enemy,2,0)?;
        self.posts.iter().copied().filter(|p|{
            allowed(*p)&&p.xy!=screen.xy&&p.xy!=enemy
                && dist(p.xy,enemy)>dist(screen.xy,enemy)
                && dist(p.xy,screen.xy)<=8&&ring.contains(p.xy,enemy)
                && segment_within(unit.xy,p.xy,&threats,here.covered)
                && gun_exposure(p.xy,&threats).covered<=here.covered
        }).min_by_key(|p|(gun_exposure(p.xy,&threats).covered,dist(p.xy,ideal),dist(p.xy,screen.xy),p.cell))
    }
    /// Short, witnessed reconnaissance legs may approach a remembered
    /// coordinate but never an unseen object handle. No modeled exposure.
    pub fn safe_step_where(&self,unit:&Unit,goal:Point,mut allowed:impl FnMut(Post)->bool)->Option<Post>{
        if !self.complete()||unit.hp<=600{return None;}
        let threats=self.threats();
        if gun_exposure(unit.xy,&threats).covered!=0{return None;}
        self.posts.iter().copied().filter(|p|allowed(*p)&&dist(p.xy,goal)<dist(unit.xy,goal)
            &&segment_within(unit.xy,p.xy,&threats,0))
            .min_by_key(|p|(dist(p.xy,goal),p.cell))
    }
}

/// Match the host's straight segment witnesses. Test intermediate cells and
/// diagonal corners too; endpoint exposure alone is not a leg review.
fn segment_within(from:Point,to:Point,threats:&[Threat],limit:i32)->bool{
    let (dx,dy)=(i32::from(to.0)-i32::from(from.0),i32::from(to.1)-i32::from(from.1));
    let len=dx.abs().max(dy.abs());
    if !(1..=4).contains(&len)||(dx!=0&&dy!=0&&dx.abs()!=dy.abs()){return false;}
    let (sx,sy)=(dx.signum(),dy.signum());
    let check=|x:i32,y:i32|match (u16::try_from(x),u16::try_from(y)){
        (Ok(x),Ok(y))=>gun_exposure((x,y),threats).covered<=limit,_=>false
    };
    (1..=len).all(|i|{
        let (x,y)=(i32::from(from.0)+i*sx,i32::from(from.1)+i*sy);
        check(x,y)&&(sx==0||sy==0||check(x-sx,y)&&check(x,y-sy))
    })
}
