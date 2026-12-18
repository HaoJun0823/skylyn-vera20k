//! M12 native-domain projection and persistent local reservation primitives.
//! No SDK reads or commands occur here. The adapter supplies fresh facts.
use crate::core::{Delegation,Domain};
use std::collections::BTreeMap;

/// Frozen host ABI ControlDomains: production=1, forces=2, abilities=4,
/// super weapons=8. Preserve all four known bits in grant equality so a
/// change in any claim invalidates old proposals. Unknown bits fail closed.
pub fn delegation(mask:i64)->Option<Delegation>{
    if !(0..=15).contains(&mask){return None;}
    Some(Delegation{production:mask&1!=0,forces:mask&2!=0,abilities:mask&4!=0,super_weapons:mask&8!=0,
        ..Default::default()})
}

/// Even a grant expansion changes the proposal's authorization epoch.
/// Unknown or mismatching fresh data always denies an old proposal.
pub fn current(planned:Delegation,live:Option<Delegation>,domain:Domain,grouped:Option<bool>)->bool{
    live==Some(planned)&&planned.allows_entity(domain,grouped)
}

/// Copilot reservations are session-local to the native match and house.
/// Raw handles are intentionally conservative: reincarnation never silently
/// releases a manual hold. Only an explicit release or a known new match does.
#[derive(Default)]
pub struct ManualHolds{houses:BTreeMap<i64,std::collections::BTreeSet<i64>>}
impl ManualHolds{
    pub fn contains(&self,house:i64,actor:i64)->bool{
        self.houses.get(&house).is_some_and(|v|v.contains(&actor))
    }
    pub fn reserve(&mut self,house:i64,actor:i64)->bool{
        house!=0&&actor!=0&&self.houses.entry(house).or_default().insert(actor)
    }
    /// All selected actors are released if all were held; otherwise all are
    /// reserved. Validate the whole explicit selection before changing it.
    pub fn toggle(&mut self,house:i64,actors:&[i64])->Option<bool>{
        if house==0||actors.is_empty()||actors.contains(&0){return None;}
        let holds=self.houses.entry(house).or_default();
        let reserve=!actors.iter().all(|id|holds.contains(id));
        for &id in actors{if reserve{holds.insert(id);}else{holds.remove(&id);}}
        Some(reserve)
    }
    pub fn for_house(&self,house:i64)->std::collections::BTreeSet<i64>{
        self.houses.get(&house).cloned().unwrap_or_default()
    }
    pub fn clear_match(&mut self){self.houses.clear();}
}
