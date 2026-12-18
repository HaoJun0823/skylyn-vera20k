//! Current-frame fire estimates and observed cohort feedback, not native hit oracles.
use super::{Contact, Unit, Point, dist};
use crate::core::{ActorId, Tick};
use crate::ra2::l0::combat::FireEstimate;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Battle {
    pub types: BTreeMap<i64,i64>,
    pub hp_milli: BTreeMap<i64,u64>,
    pub pairs: BTreeMap<(i64,i64),FireEstimate>,
}
impl Battle {
    pub fn fire(&self, ty:i64, target:i64) -> Option<FireEstimate> {
        self.pairs.get(&(ty,*self.types.get(&target)?)).copied()
    }
    /// Each actor contributes once, averaged across opposing types/actors.
    /// Unknown pairs invalidate the comparison.
    pub fn advantage(&self, anchor:Point, goal:Point, free:&[&Unit], contacts:&[Contact]) -> Option<bool> {
        let friends:Vec<_> = free.iter().filter(|u| dist(u.xy,anchor)<=12).collect();
        let enemies:Vec<_> = contacts.iter().filter(|c| dist(c.xy,goal)<=12).collect();
        if friends.is_empty() || enemies.is_empty() { return None; }
        let mut ours=0u128;
        let mut theirs=0u128;
        for u in &friends {
            for c in &enemies {
                let ty=*self.types.get(&c.target)?;
                ours += u128::from(self.fire(u.ty,c.target)?.output90_milli);
                theirs += u128::from(self.pairs.get(&(ty,u.ty))?.output90_milli);
            }
        }
        // Same pair count; compare per-side aggregate mean output.
        Some(ours>0 && ours * friends.len() as u128 * 100 >= theirs * enemies.len() as u128 * 125)
    }
    pub fn covered(&self, target:i64, types:impl IntoIterator<Item=i64>) -> Option<bool> {
        let hp=*self.hp_milli.get(&target)?;
        let mut volley=0u64;
        for ty in types { volley=volley.saturating_add(self.fire(ty,target)?.volley_milli); }
        Some(volley>=hp)
    }
}

#[derive(Default)]
pub(super) struct Review {
    pub members:BTreeMap<ActorId,(i64,u16)>,
    pub target:i64,
    pub until:Tick,
    pub initial_target_hp:Option<u64>,
}
impl Review {
    /// Missing or changed identities are unknown, not destroyed.
    pub fn damaged(&self, units:&[Unit]) -> bool {
        if self.members.is_empty() { return false; }
        let mut before=0u64;
        let mut after=0u64;
        for (id,(ty,hp)) in &self.members {
            let Some(u)=units.iter().find(|u| u.id==*id && u.ty==*ty) else { return false; };
            before+=u64::from(*hp);
            after+=u64::from(u.hp.min(*hp));
        }
        before>0 && after*100<=before*70
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn unit(id:i64,hp:u16)->Unit {
        Unit { id:ActorId {session:1,native:id,incarnation:1},ty:1,xy:(10,10),
            idle:true,firing:false,target:None,hp,interruptible:true,posts:vec![] }
    }
    fn fire(v:u64)->FireEstimate { FireEstimate {volley_milli:v,output90_milli:v,..Default::default()} }
    #[test]
    fn coverage_uses_volley_not_actor_count() {
        let mut b=Battle::default();
        b.types.insert(9,2); b.hp_milli.insert(9,100_000);
        b.pairs.insert((1,2),fire(60_000));
        assert_eq!(b.covered(9,[1]),Some(false));
        assert_eq!(b.covered(9,[1,1]),Some(true));
        assert_eq!(b.covered(9,[1,3]),None);
    }
    #[test]
    fn power_comparison_requires_both_directions() {
        let mut b=Battle::default(); b.types.insert(9,2);
        let u=unit(1,1000);
        let c=Contact {target:9,cell:crate::ra2::CellKey(9),xy:(10,10),building:false};
        b.pairs.insert((1,2),fire(100));
        assert_eq!(b.advantage((10,10),(10,10),&[&u],&[c]),None);
        b.pairs.insert((2,1),fire(200));
        assert_eq!(b.advantage((10,10),(10,10),&[&u],&[c]),Some(false));
        b.pairs.insert((2,1),fire(50));
        assert_eq!(b.advantage((10,10),(10,10),&[&u],&[c]),Some(true));
    }
    #[test]
    fn cohort_missing_is_not_death() {
        let u=unit(1,1000);
        let mut r=Review::default(); r.members.insert(u.id,(u.ty,u.hp));
        assert!(!r.damaged(&[]));
        assert!(r.damaged(&[unit(1,600)]));
        assert!(!r.damaged(&[unit(1,900)]));
    }
}
