//! Pure placement geometry ported from legacy sim/control/placement.rs.
use std::collections::{BTreeSet,VecDeque};
const BUILDING_GAP_CELLS:i32=2;
const SECTORS:usize=8;
pub fn gap_for(foundation: (u16, u16)) -> i32 {
    if foundation.0.max(foundation.1) >= 3 {
        1
    } else {
        BUILDING_GAP_CELLS
    }
}

pub fn rect_distance(cell: (u16, u16), origin: (u16, u16), foundation: (u16, u16)) -> i32 {
    let (w, h) = (
        i32::from(foundation.0.max(1)),
        i32::from(foundation.1.max(1)),
    );
    let (x, y) = (i32::from(cell.0), i32::from(cell.1));
    let (ox, oy) = (i32::from(origin.0), i32::from(origin.1));
    let dx = if x < ox {
        ox - x
    } else if x >= ox + w {
        x - (ox + w) + 1
    } else {
        0
    };
    let dy = if y < oy {
        oy - y
    } else if y >= oy + h {
        y - (oy + h) + 1
    } else {
        0
    };
    dx.max(dy)
}

pub fn foundation_gap(a:(u16,u16),af:(u16,u16),b:(u16,u16),bf:(u16,u16))->i32{
    let axis=|a:u16,aw:u16,b:u16,bw:u16|{
        let a=i32::from(a);let b=i32::from(b);
        (b-a-i32::from(aw.max(1))+1).max(a-b-i32::from(bw.max(1))+1).max(0)
    };
    axis(a.0,af.0,b.0,bf.0).max(axis(a.1,af.1,b.1,bf.1))
}

pub fn local_escape_connected(origin:(u16,u16), foundation:(u16,u16),
    radius:i32, passable:impl Fn((u16,u16))->bool) -> bool
{
    let (ox,oy)=(i32::from(origin.0),i32::from(origin.1));
    let (w,h)=(i32::from(foundation.0.max(1)),i32::from(foundation.1.max(1)));
    let min_x=ox-radius;let max_x=ox+w-1+radius;
    let min_y=oy-radius;let max_y=oy+h-1+radius;
    let mut queue=VecDeque::new();
    let mut visited=BTreeSet::new();
    for side in 0..4 {
        let len=if side<2{w}else{h};
        for step in 0..len {
            let (x,y)=match side {
                0=>(ox+step,oy-1), 1=>(ox+step,oy+h),
                2=>(ox-1,oy+step),_=>(ox+w,oy+step),
            };
            let (Ok(x),Ok(y))=(u16::try_from(x),u16::try_from(y))else{continue;};
            if passable((x,y))&&visited.insert((x,y)){
                queue.push_back((x,y));
            }
        }
    }
    while let Some((x,y))=queue.pop_front(){
        let (px,py)=(i32::from(x),i32::from(y));
        if px<=min_x||px>=max_x||py<=min_y||py>=max_y{
            return true;
        }
        for (dx,dy) in [(0,-1),(1,0),(0,1),(-1,0)] {
            let (nx,ny)=(px+dx,py+dy);
            if nx<min_x||nx>max_x||ny<min_y||ny>max_y{continue;}
            let (Ok(nx),Ok(ny))=(u16::try_from(nx),u16::try_from(ny))else{continue;};
            if visited.insert((nx,ny))&&passable((nx,ny)){
                queue.push_back((nx,ny));
            }
        }
    }
    false
}

pub fn sector_of(origin: Option<(u16, u16)>, cell: (u16, u16)) -> usize {
    let Some(origin) = origin else {
        return 0;
    };
    let (dx, dy) = (
        i32::from(cell.0) - i32::from(origin.0),
        i32::from(cell.1) - i32::from(origin.1),
    );
    let (ax, ay) = (dx.abs(), dy.abs());
    match (dx >= 0, dy >= 0, ax >= 2 * ay, ay >= 2 * ax) {
        (true, _, true, _) => 0,  // east
        (false, _, true, _) => 4, // west
        (_, false, _, true) => 2, // north
        (_, true, _, true) => 6,  // south
        (true, false, ..) => 1,   // north-east
        (false, false, ..) => 3,  // north-west
        (false, true, ..) => 5,   // south-west
        (true, true, ..) => 7,    // south-east
    }
}

pub fn sector_counts(origin: Option<(u16, u16)>, anchors: &[(u16, u16)]) -> [i32; SECTORS] {
    let mut counts = [0_i32; SECTORS];
    for cell in anchors {
        counts[sector_of(origin, *cell)] += 1;
    }
    counts
}

/// A bounded local counterfactual. Unknown terrain is not treated as open.
/// None means the supplied survey is incomplete or outside the search budget.
pub fn preserves_exit(origin:(u16,u16),size:(u16,u16),radius:i32,
    proposed:(u16,u16),footprint:(u16,u16),
    passable:impl Fn((u16,u16))->Option<bool>)->Option<bool>{
    if !(1..=12).contains(&radius)||size.0==0||size.1==0||size.0>32||size.1>32{return None;}
    let mut known=std::collections::BTreeMap::new();
    for x in (i32::from(origin.0)-radius).max(0)..=(i32::from(origin.0)+i32::from(size.0)-1+radius).min(65535){
        for y in (i32::from(origin.1)-radius).max(0)..=(i32::from(origin.1)+i32::from(size.1)-1+radius).min(65535){
            let cell=(x as u16,y as u16);
            known.insert(cell,passable(cell)?);
        }
    }
    let before=local_escape_connected(origin,size,radius,|c|known.get(&c)==Some(&true));
    let after=local_escape_connected(origin,size,radius,|c|known.get(&c)==Some(&true)&&rect_distance(c,proposed,footprint)>0);
    Some(!before||after)
}


use crate::core::Fact;
use crate::ra2::world::CellKey;
#[derive(Clone,Debug)]
pub struct SiteCandidate {
    pub cell:CellKey,
    pub xy:(u16,u16),
    pub ring:u16,
    pub openness:u32,
    pub native_legal:Fact<bool>,
    pub exit_preserved:Fact<bool>,
    pub too_close:bool,
    pub covers_reserved:bool,
    pub ore_coverage:u32,
    pub separation:u32,
}
/// Adapted legacy generic layout ranking. Only positively legal sites
/// preserving observed exits participate. Tight spacing is a fallback,
/// never a relaxation of native legality or exit preservation.
pub fn rank_sites(mut sites:Vec<SiteCandidate>,yard:(u16,u16),
    anchors:&[(u16,u16)],prefer_ore:bool)->Vec<SiteCandidate>{
    sites.retain(|s|s.native_legal.known()==Some(&true)
        &&s.exit_preserved.known()==Some(&true)&&s.ring<=12);
    if sites.iter().any(|s|!s.too_close){sites.retain(|s|!s.too_close);}
    let Some(nearest)=sites.iter().map(|s|s.ring).min() else{return sites;};
    let window=if prefer_ore{12}else{nearest.saturating_add(4)};
    sites.retain(|s|s.ring<=window);
    let floor=sites.iter().map(|s|u64::from(s.openness)).max().unwrap_or(0)*3/5;
    sites.retain(|s|u64::from(s.openness)>=floor);
    let sectors=sector_counts(Some(yard),anchors);
    sites.sort_by_key(|s|(s.covers_reserved,
        std::cmp::Reverse(if prefer_ore{s.ore_coverage}else{0}),
        std::cmp::Reverse(s.separation),sectors[sector_of(Some(yard),s.xy)],
        std::cmp::Reverse(s.openness),s.ring,rect_distance(s.xy,yard,(1,1)),s.xy.1,s.xy.0,s.cell));
    let mut seen=BTreeSet::new();
    sites.retain(|s|seen.insert(s.cell));
    sites
}

#[derive(Clone, Debug)]
pub struct DeploymentCandidate {
    pub site: SiteCandidate,
    /// The native adapter's settled-site risk review, including the required
    /// route and local-support evidence for this building class.
    pub settled: Fact<bool>,
    /// For a bunker/garrison site, a real compatible occupant and useful safe
    /// coverage were observed. Empty adjacency alone is not enough.
    pub fortification_useful: Fact<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeploymentPurpose {
    General,
    ProtectedCore { home: Option<(u16, u16)> },
    Service {
        home: Option<(u16, u16)>,
        yard_count: usize,
        safe_yards: Vec<(u16, u16)>,
    },
    AssetDefense { anchor: (u16, u16), radius: i32 },
    Fortification,
}

/// Legacy capital buildings stay near the operational base. If no home yard
/// is observed, the old predicate left core plots open for the survey to judge.
pub fn core_plot(home: Option<(u16, u16)>, cell: (u16, u16)) -> bool {
    home.is_none_or(|home| super::site_risk::cell_distance(home, cell) <= 24)
}

/// A service structure may use the primary base or a real safe secondary yard.
/// With no standing yard, preserve the legacy fallback to the core radius.
pub fn service_plot(
    home: Option<(u16, u16)>,
    yard_count: usize,
    safe_yards: &[(u16, u16)],
    cell: (u16, u16),
) -> bool {
    if yard_count == 0 {
        return core_plot(home, cell);
    }
    home.is_some_and(|home| super::site_risk::cell_distance(home, cell) <= 24)
        || safe_yards
            .iter()
            .any(|yard| super::site_risk::cell_distance(*yard, cell) <= 15)
}

fn purpose_admits(candidate: &DeploymentCandidate, purpose: &DeploymentPurpose) -> bool {
    let xy = candidate.site.xy;
    match purpose {
        DeploymentPurpose::General => true,
        DeploymentPurpose::ProtectedCore { home } => {
            core_plot(*home, xy) && candidate.settled.known() == Some(&true)
        }
        DeploymentPurpose::Service {
            home,
            yard_count,
            safe_yards,
        } => {
            service_plot(*home, *yard_count, safe_yards, xy)
                && candidate.settled.known() == Some(&true)
        }
        DeploymentPurpose::AssetDefense { anchor, radius } => {
            *radius >= 0
                && super::site_risk::cell_distance(*anchor, xy) <= *radius
                && candidate.settled.known() == Some(&true)
        }
        DeploymentPurpose::Fortification => {
            candidate.fortification_useful.known() == Some(&true)
        }
    }
}

/// Apply building-specific site rules first, then preserve the ordinary site
/// ranking, wall reservation, exit, ore and sector ordering.
pub fn select_deployment_site(
    candidates: &[DeploymentCandidate],
    purpose: &DeploymentPurpose,
    yard: (u16, u16),
    anchors: &[(u16, u16)],
    prefer_ore: bool,
) -> Option<SiteCandidate> {
    let sites = candidates
        .iter()
        .filter(|candidate| {
            candidate.site.native_legal.known() == Some(&true)
                && candidate.site.exit_preserved.known() == Some(&true)
                && purpose_admits(candidate, purpose)
        })
        .map(|candidate| candidate.site.clone())
        .collect();
    rank_sites(sites, yard, anchors, prefer_ore)
        .into_iter()
        .next()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementBlockers {
    pub blocked: bool,
    pub is_wall: bool,
    pub forces_enabled: bool,
    /// True only when every blocker is an AI-controlled owned ground unit.
    pub all_ai_controlled: Fact<bool>,
    pub clear_timed_out: bool,
    pub retry_ready: bool,
    pub legal_after_clear: Fact<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementBlockerAction {
    Place,
    ScatterOwnedUnits,
    Wait,
    SearchAnotherSite,
}

/// A completed wall never falls back to an arbitrary plot. Other completed
/// buildings may clear only AI-controlled owned units, and only while the
/// native survey still admits that exact footprint.
pub fn blocker_action(facts: &PlacementBlockers) -> PlacementBlockerAction {
    if !facts.blocked {
        return if facts.legal_after_clear.known() == Some(&true) {
            PlacementBlockerAction::Place
        } else {
            PlacementBlockerAction::SearchAnotherSite
        };
    }
    if facts.is_wall
        || !facts.forces_enabled
        || facts.all_ai_controlled.known() != Some(&true)
        || facts.clear_timed_out
        || facts.legal_after_clear.known() != Some(&true)
    {
        return PlacementBlockerAction::SearchAnotherSite;
    }
    if facts.retry_ready {
        PlacementBlockerAction::ScatterOwnedUnits
    } else {
        PlacementBlockerAction::Wait
    }
}

#[cfg(test)]
mod deployment_tests {
    use super::*;

    fn candidate(xy: (u16, u16), settled: bool, useful: bool) -> DeploymentCandidate {
        DeploymentCandidate {
            site: SiteCandidate {
                cell: CellKey(i64::from(xy.0) * 65_536 + i64::from(xy.1)),
                xy,
                ring: 2,
                openness: 10,
                native_legal: Fact::Known(true),
                exit_preserved: Fact::Known(true),
                too_close: false,
                covers_reserved: false,
                ore_coverage: 0,
                separation: 0,
            },
            settled: Fact::Known(settled),
            fortification_useful: Fact::Known(useful),
        }
    }

    #[test]
    fn core_and_service_plots_use_primary_and_safe_secondary_yards() {
        assert!(core_plot(Some((20, 20)), (44, 20)));
        assert!(!core_plot(Some((20, 20)), (45, 20)));
        assert!(service_plot(Some((20, 20)), 2, &[(80, 80)], (95, 80)));
        assert!(!service_plot(Some((20, 20)), 2, &[(80, 80)], (96, 80)));
        assert!(service_plot(None, 0, &[], (60, 60)));
        assert!(!service_plot(None, 1, &[], (60, 60)));
    }

    #[test]
    fn deployment_requires_purpose_specific_safe_site_evidence() {
        let candidates = [
            candidate((24, 20), false, true),
            candidate((22, 20), true, false),
            candidate((21, 20), true, false),
        ];
        let core = select_deployment_site(
            &candidates,
            &DeploymentPurpose::ProtectedCore { home: Some((20, 20)) },
            (20, 20),
            &[],
            false,
        )
        .unwrap();
        assert_eq!(core.xy, (21, 20));
        let fortification = select_deployment_site(
            &candidates,
            &DeploymentPurpose::Fortification,
            (20, 20),
            &[],
            false,
        )
        .unwrap();
        assert_eq!(fortification.xy, (24, 20));
    }

    #[test]
    fn native_legality_and_exit_survey_are_never_relaxed() {
        let mut site = candidate((20, 20), true, true);
        site.site.native_legal = Fact::Unknown;
        let result = select_deployment_site(
            &[site],
            &DeploymentPurpose::General,
            (20, 20),
            &[],
            false,
        );
        assert!(result.is_none());
    }

    #[test]
    fn only_safe_owned_unit_blockers_are_scattered_for_regular_buildings() {
        let clear = PlacementBlockers {
            blocked: false,
            is_wall: false,
            forces_enabled: true,
            all_ai_controlled: Fact::Known(true),
            clear_timed_out: false,
            retry_ready: true,
            legal_after_clear: Fact::Known(true),
        };
        assert_eq!(blocker_action(&clear), PlacementBlockerAction::Place);
        assert_eq!(
            blocker_action(&PlacementBlockers { blocked: true, retry_ready: true, ..clear.clone() }),
            PlacementBlockerAction::ScatterOwnedUnits
        );
        assert_eq!(
            blocker_action(&PlacementBlockers { blocked: true, is_wall: true, ..clear.clone() }),
            PlacementBlockerAction::SearchAnotherSite
        );
        assert_eq!(
            blocker_action(&PlacementBlockers { blocked: true, retry_ready: false, ..clear.clone() }),
            PlacementBlockerAction::Wait
        );
        assert_eq!(
            blocker_action(&PlacementBlockers { blocked: true, all_ai_controlled: Fact::Unknown, ..clear.clone() }),
            PlacementBlockerAction::SearchAnotherSite
        );
        assert_eq!(
            blocker_action(&PlacementBlockers { blocked: true, legal_after_clear: Fact::Unknown, ..clear }),
            PlacementBlockerAction::SearchAnotherSite
        );
    }
}
