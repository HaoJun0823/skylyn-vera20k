//! Strategic memory is advice only. Remembered cells never become attack targets.
use super::{Contact, Point, Front, dist};
use crate::ra2::CellKey;
use crate::core::Tick;
use std::collections::BTreeMap;
#[derive(Clone, Copy)]
struct Site { cell: CellKey, xy: Point, owner: Option<i64>, seen: Tick }
#[derive(Default)]
pub struct Board {
    sites: BTreeMap<Point, Site>,
    focus: Option<(i64, Tick)>,
}
impl Board {
    pub fn observe(&mut self, now: Tick, front: &Front) {
        self.sites.retain(|_,s| now.saturating_sub(s.seen)<5400);
        for c in front.contacts.iter().filter(|c| c.building) {
            self.sites.insert(c.xy,Site {cell:c.cell,xy:c.xy,
                owner:front.owners.get(&c.target).copied(),seen:now});
        }
        while self.sites.len()>128 {
            let Some(key)=self.sites.iter().min_by_key(|(p,s)|(s.seen,**p)).map(|(p,_)|*p) else {break;};
            self.sites.remove(&key);
        }
        if self.focus.is_some_and(|(_,until)| now>=until) { self.focus=None; }
        if self.focus.is_none() {
            self.focus=front.contacts.iter().filter(|c|c.building && front.owners.contains_key(&c.target))
                .min_by_key(|c|(front.bases.iter().map(|b|dist(*b,c.xy)).min().unwrap_or(0),c.target))
                .and_then(|c|front.owners.get(&c.target).map(|o|(*o,now.saturating_add(900))));
        }
    }
    pub fn penalty(&self, c:&Contact, front:&Front)->i64 {
        match (self.focus,front.owners.get(&c.target)) {
            (Some((owner,_)),Some(other)) if owner!=*other => 12,
            _=>0,
        }
    }
    pub fn revisits(&self, now:Tick)->impl Iterator<Item=(CellKey,Point)>+'_ {
        self.sites.values().filter(move |s|now.saturating_sub(s.seen)>=180)
            .map(|s|(s.cell,s.xy))
    }
    pub fn remembered(&self)->Option<Point> {
        self.sites.values().max_by_key(|s|(self.focus.is_some_and(|(o,_)|s.owner==Some(o)),s.seen,s.xy)).map(|s|s.xy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame()->Front {
        Front {points:vec![],units:vec![],bases:vec![(0,0)],complete:true,
            contacts:vec![Contact {target:1,cell:CellKey(1),xy:(30,30),building:true},
                Contact {target:2,cell:CellKey(2),xy:(60,60),building:true}],
            owners:BTreeMap::from([(1,10),(2,20)]),intel:Default::default(),battle:Default::default()}
    }
    #[test]
    fn focus_prefers_near_house_and_survives_missing_sight() {
        let mut b=Board::default(); let mut f=frame(); b.observe(0,&f);
        assert_eq!(b.penalty(&f.contacts[1],&f),12);
        f.contacts.remove(0); b.observe(300,&f);
        assert_eq!(b.penalty(&f.contacts[0],&f),12);
        b.observe(901,&f); assert_eq!(b.penalty(&f.contacts[0],&f),0);
    }
    #[test]
    fn memory_is_coordinate_only_and_expires() {
        let mut b=Board::default(); let mut f=frame(); b.observe(0,&f);
        f.contacts.clear(); f.complete=false; b.observe(200,&f);
        assert_eq!(b.revisits(200).count(),2);
        b.observe(5400,&f); assert_eq!(b.revisits(5400).count(),0);
    }
}
