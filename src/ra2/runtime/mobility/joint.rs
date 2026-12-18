//! M17 current-evidence joint target director. This is a bounded allocation
//! policy, not proof that a weapon can engage, that a ground unit has the same
//! actual target, or that the theater has been conquered.
use super::{Contact,TargetDomain,distance};
use super::super::{campaign::Directive,theater::Frame,HostSnapshot,Runtime};
use crate::core::*;
use std::collections::BTreeSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mode{Defense,ShoreSupport,SeaControl}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Focus{
    pub at:Tick,pub mode:Mode,pub target:Contact,
    /// Current local land fighters and attacking missions, not exact
    /// per-target fire or a promise of damage.
    pub land:u8,pub pressing:u8,
}
fn usable(c:Contact)->bool{c.id!=0&&c.ty!=0&&c.hp>0&&c.at.cell.0!=0}
/// When campaign is absent, this is a projection hint only. The actual
/// Runtime requires a current Commit/Cleanup directive for shore support.
pub fn select(frame:&Frame,campaign:Option<&Directive>,protected:&BTreeSet<i64>,preview:bool)->Option<Focus>{
    if let Some(d)=frame.defense().filter(|d|usable(d.target)&&d.target.domain!=TargetDomain::Air){
        return Some(Focus{at:frame.at,mode:Mode::Defense,target:d.target,land:0,pressing:0});
    }
    if !frame.contacts_complete||!frame.fighters_complete||frame.force().is_none(){return None;}
    let shore_allowed=preview||campaign.is_some_and(|c|c.at==frame.at&&c.advance());
    if shore_allowed{
        let shore=frame.contacts.iter().copied().filter(|c|usable(*c)&&c.domain==TargetDomain::Land
            &&!protected.contains(&c.id)&& (preview||campaign.is_some_and(|d|d.targets.contains(&(c.id,c.ty)))))
            .filter_map(|target|{
                let local:Vec<_>=frame.fighters.iter().filter(|u|u.domain==TargetDomain::Land&&u.hp>=700
                    &&distance(u.at,target.at)<=16).collect();
                let pressing=local.iter().filter(|u|u.attacking).count();
                let air_or_sea=frame.fighters.iter().any(|u|u.domain!=TargetDomain::Land&&u.hp>=800
                    &&distance(u.at,target.at)<=32);
                if local.len()<4||pressing<2||!air_or_sea{return None;}
                let rank=campaign.and_then(|d|d.targets.iter().position(|&v|v==(target.id,target.ty))).unwrap_or(usize::MAX);
                Some(((rank,!target.building,std::cmp::Reverse(pressing),std::cmp::Reverse(local.len()),target.id),
                    Focus{at:frame.at,mode:Mode::ShoreSupport,target,land:local.len().min(255) as u8,pressing:pressing.min(255) as u8}))
            }).min_by_key(|x|x.0).map(|x|x.1);
        if shore.is_some(){return shore;}
    }
    frame.contacts.iter().copied().filter(|c|usable(*c)&&c.domain==TargetDomain::Sea&&!protected.contains(&c.id))
        .filter_map(|target|{
            let sea=frame.fighters.iter().filter(|u|u.domain==TargetDomain::Sea&&u.hp>=700&&distance(u.at,target.at)<=24).count();
            if sea<2{return None;}
            Some(((std::cmp::Reverse(sea),target.id),Focus{at:frame.at,mode:Mode::SeaControl,target,land:0,pressing:0}))
        }).min_by_key(|x|x.0).map(|x|x.1)
}
impl Runtime{
    pub fn joint_focus(&self,now:Tick)->Option<Focus>{self.mobility.joint.filter(|f|f.at==now)}
    pub(in crate::ra2::runtime) fn refresh_joint(&mut self,f:&HostSnapshot){
        self.mobility.joint=None;
        let Some(frame)=f.aux_production.theater.as_ref().filter(|t|t.at==f.now&&f.stamp.tick==f.now
            &&f.own_pages>0&&t.cores.iter().all(|c|c.live(f))
            &&t.contacts.iter().all(|c|!f.own_handles.contains(&c.id))
            &&t.fighters.iter().all(|u|f.own_types.contains(&(u.id,u.ty))))else{return;};
        let mut current=frame.clone();
        let blocked=self.specialist_blocked();
        // A read-only sample of an unauthorized or already tasked formation
        // must not create a new offensive joint force witness.
        current.fighters.retain(|u|f.auth.permits(u.id,Domain::Forces)&&!blocked.contains(&u.id.native));
        let protected=self.mobility_protected(f);
        let d=self.campaign_directive(f.now);
        self.mobility.joint=select(&current,d.as_ref(),&protected,false);
    }
    pub(super) fn mobility_protected(&self,f:&HostSnapshot)->BTreeSet<i64>{
        let mut p:BTreeSet<_>=self.specialist_targets().into_iter().map(|t|t.raw).collect();
        p.extend(self.group_sites().into_iter().map(|s|s.raw));
        if let Some(t)=&f.aux_production.theater{
            p.extend(t.contacts.iter().filter(|c|self.l2.holder(&Resource::Shared(format!("specialist.target:{}",c.id))).is_some()).map(|c|c.id));
        }
        if let Some(t)=&f.aux_production.operations{
            p.extend(t.contacts.iter().filter(|c|self.l2.holder(&Resource::Shared(format!("specialist.target:{}",c.id))).is_some()).map(|c|c.id));
        }
        p
    }
}
