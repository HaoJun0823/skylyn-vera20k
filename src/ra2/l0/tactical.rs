//! Portable parts of legacy assist/threats.rs, kite.rs and dodge.rs.
//! All distances are RA2 grid cells; only the adapter's current lawful
//! per-actor observations supply threats and admissible native posts.
//! GPL-3.0-only, inherited from the implementation repository.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threat {
    pub entity_id: u64,
    pub cell: (u16, u16),
    pub reach: i32,
    pub points: i32,
}
fn distance(a: (u16,u16), b: (u16,u16)) -> i32 {
    i32::from(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exposure { pub covered: i32, pub nearest: i32 }
impl Exposure {
    fn rank(self) -> (i32,i32) { (self.covered, -self.nearest) }
}
pub fn gun_exposure(cell: (u16,u16), threats: &[Threat]) -> Exposure {
    let mut covered = 0i32;
    let mut nearest = i32::MAX;
    for t in threats {
        let d = distance(cell,t.cell);
        if t.reach < 0 || d > t.reach { continue; }
        covered = covered.saturating_add(1);
        nearest = nearest.min(d);
    }
    Exposure { covered, nearest }
}
const STEPS: [(i32,i32);8] = [(0,-1),(-1,0),(1,0),(0,1),(-1,-1),(1,-1),(-1,1),(1,1)];
/// Original exposure-first, own-target-distance-second ranking and tie order.
pub fn step_out_where(cell: (u16,u16), threats: &[Threat], target: Option<(u16,u16)>,
    mut admissible: impl FnMut((u16,u16))->bool) -> Option<(u16,u16)>
{
    let here = gun_exposure(cell, threats);
    if here.covered == 0 { return None; }
    let mut best: Option<((u16,u16), Exposure, i32)> = None;
    for (dx,dy) in STEPS {
        let (Ok(x),Ok(y)) = (u16::try_from(i32::from(cell.0)+dx),u16::try_from(i32::from(cell.1)+dy)) else { continue; };
        if !admissible((x,y)) { continue; }
        let exposure = gun_exposure((x,y),threats);
        let reach = target.map_or(0, |t| distance((x,y),t));
        if best.is_none_or(|(_,e,r)| (exposure.rank(),reach)<(e.rank(),r)) { best=Some(((x,y),exposure,reach)); }
    }
    best.filter(|(_,e,_)| e.rank()<here.rank()).map(|(cell,_,_)|cell)
}

pub const REACTION_FRAMES: u32 = 2;
const MAX_STEP_CELLS: i32 = 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shell {
    pub impact: (i32,i32),
    pub frames: u32,
    pub damage: i32,
    pub spread: i32,
}
/// Chebyshev spread test retained from legacy dodge; wide arithmetic avoids
/// overflow on malformed or modded coordinates.
pub fn shell_exposure(cell: (i32,i32), t: &Shell) -> i32 {
    if t.damage <= 0 || t.spread < 0 { return 0; }
    let d = i64::from(cell.0.abs_diff(t.impact.0).max(cell.1.abs_diff(t.impact.1)));
    (i64::from(t.spread)+1-d).clamp(0,i64::from(i32::MAX)) as i32
}
pub fn exposure_to_all(cell: (i32,i32), threats: &[Shell]) -> i32 {
    threats.iter().fold(0i32, |sum,t| sum.saturating_add(shell_exposure(cell,t)))
}
/// Legacy radius and ranking, with the caller supplying native reachability
/// and timing. An out-of-bounds cell is never passed to the predicate.
pub fn escape_cell_where(cell: (u16,u16), threats: &[Shell], extent: (u16,u16),
    mut allowed: impl FnMut((u16,u16))->bool) -> Option<(u16,u16)>
{
    if cell.0>=extent.0 || cell.1>=extent.1 { return None; }
    let here=(i32::from(cell.0),i32::from(cell.1));
    let current=exposure_to_all(here,threats);
    if current==0 { return None; }
    let radius=threats.iter().map(|t|t.spread.saturating_add(1)).max().unwrap_or(1).clamp(1,MAX_STEP_CELLS);
    let mut best:Option<((u16,u16),i32,i32)>=None;
    for dy in -radius..=radius { for dx in -radius..=radius {
        if dx==0 && dy==0 { continue; }
        let (Ok(x),Ok(y))=(u16::try_from(here.0+dx),u16::try_from(here.1+dy)) else { continue; };
        if x>=extent.0 || y>=extent.1 { continue; }
        let exposure=exposure_to_all((i32::from(x),i32::from(y)),threats);
        let distance=dx.abs().max(dy.abs());
        if exposure<current && best.is_none_or(|(_,e,d)|(exposure,distance)<(e,d)) && allowed((x,y)) {
            best=Some(((x,y),exposure,distance));
        }
    }}
    best.map(|(cell,_,_)|cell)
}
/// Legacy timing arithmetic: 256 leptons/cell. A speed estimate alone is
/// never proof of a traversable route; execution also needs a verified post.
pub fn can_clear(cells:u32, leptons_per_frame:i32, frames:u32, reaction_frames:u32)->bool {
    if cells==0 || leptons_per_frame<=0 { return false; }
    let walk=(u64::from(cells)*256).div_ceil(leptons_per_frame as u64);
    walk.saturating_add(u64::from(reaction_frames))<=u64::from(frames)
}
