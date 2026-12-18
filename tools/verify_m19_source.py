#!/usr/bin/env python3
"""M19 S0 source/provenance audit only. No Rust or native execution claim."""
import argparse,hashlib,json,re,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def read(p):return (ROOT/p).read_text(encoding='utf-8')
def sha(b):return hashlib.sha256(b).hexdigest()
def require(s,terms):
    for v in terms:assert v in s,v
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--sdk',type=Path,required=True);p.add_argument('--engine',type=Path,required=True)
    a=p.parse_args()
    policy=read('src/ra2/runtime/long_game.rs');host=read('adapters/shared/host/long_game.rs')
    writer=read('adapters/shared/host.rs');runtime=read('src/ra2/runtime.rs')
    require(policy,[
        'const SAMPLE_GAP:Tick=300','const RETRY:Tick=120','const FRESH:Tick=900','const RESEED:Tick=3600',
        'const MAX_BAYS:usize=8','const MAX_COVERAGE:usize=256',
        'self.at==now&&self.bay==probe.bay&&self.center.cell==self.bay.cell&&self.complete',
        '(8..=24).contains(&self.rows.len())','m::distance(r.at,self.center)<=24',
        'ctx==(self.miner_ty,self.zone)','eq(probe.points.iter().copied())',
        'self.rows.iter().all(|r|r.amount>0&&!probe.excluded.contains(&r.at.cell))','now-self.last>FRESH',
        'self.low>=2&&self.amount.saturating_mul(4)<=self.baseline',
        'self.panels.retain(|_,p|self.live.contains(&p.bay))','self.probe(now).as_ref()!=Some(probe)',
        'p.next_seed=now.saturating_add(FRESH)','self.attempts.insert(probe.bay.id,now)',
        'self.live.len()<=MAX_BAYS','self.long_game.coverage.recent(now)',
        'self.mobility_patrol_goals(now)','self.combat_recon_goals()','self.ability_watches()',
        'now-w.sent<=FRESH','m::distance(q,p)<=3','t.contacts_complete&&t.force().is_some()',
        'u.idle&&!u.attacking&&u.hp>=400','m::distance(u.at,c.at)>18',
        '(1..=4).contains(&m::distance(u.at,self.post))',
        'm::distance(self.post,self.home.at)<m::distance(u.at,self.home.at)',
        'self.strategy.recovery_spending()','self.strategy.rebuilding_force()','Phase::Refit',
        'Posture::Rally','Posture::Search','t.contacts.is_empty()','self.ore_evidence(f).is_some_and(|e|e.lower_stock>=16)',
        'f.own_types.contains(&(p.bay.id,p.bay.ty))','f.auth.permits(id,Domain::Forces)',
        'self.l2.permits_revision(leg.task,1,id,Domain::Forces',
        'now>leg.sent&&current.is_some_and(|u|u.at==q.post&&u.idle)',
        'self.gateway.observe_reversible(id,leg.task,1,&Order::Regroup{q},now)',
        'self.specialist_blocked().contains(&id.native)','self.combat_priority().contains(&id)',
        'self.l2.holder(&Resource::Actor(id)).is_some()','h.conflicts(q.actor.at,q.post)',
        'combat.post:{}','self.gateway.submit(&self.l2,&f.auth,now,p,sink)',
        'deadline:now.saturating_add(240),no_progress_limit:180','self.outcomes.len()>16','RegroupResult::TimedOutUnknown'])
    assert not re.search(r'\b(client::|vera20k_sdk::|Command::)',policy)
    require(host,['Prop::Revealed)==Ok(1)','Prop::Obstructed).is_ok()','Prop::Ore).ok()?',
        'Prop::BridgeDeck)!=Ok(0)','client::get(c,zone)!=Ok(z)','client::get(c,pass)!=Ok(1)',
        'client::get(b,Prop::Owner)!=Ok(me.0)','client::get(u,Prop::Owner)!=Ok(me.0)','Prop::OnMap)!=Ok(1)',
        'Find::cells().near(Cell(bay.cell.0),24*256).seen_by(me)',
        'where_prop(Prop::Ore,Op::Gt,0)','scan.incomplete.is_some_and(|v|v!=Incomplete::PageLimit)',
        'collect::<Option<Vec<_>>>()?','rows.len()<8','rows.len()>=24','probe.excluded.contains(&p.cell)',
        'min_by_key(|a|(m::distance(p,mobility::post(Cell(a.cell.0))),a.id))',
        'f.scout_seen.contains','s.at==now','w.cells.contains(p)','u.kind==m::Kind::Sea&&u.at==p&&own.contains(&(id,u.ty))',
        'frame.sight.len()>=48','if !frame.sight.contains(&p)&&visible(p)',
        'theater::step(t,u,home,FLOOR)','f.regroup==Some(q)','ledger.own(a.id.native)',
        'ledger.own(q.home.id.native)','theater::fighter(me,a.id,a.ty,m::TargetDomain::Land)!=Some(a)',
        'n.mission!=f::tactical::Mission::Idle||n.target!=0||n.destination!=0',
        'theater::hazard_rows(t,a.ty,floor)','mobility::risk_clear(a.at,q.post,&h)','engagement::clear_segment'])
    assert not re.search(r'\b(client::send|Order::attack|Find::objects\(|Command::)',host)
    require(runtime,['pub mod long_game','self.observe_long_game(f)','self.long_game_step(f,!specialist_attempted&&!theater_attempted&&!expansion_attempted,sink)',
        'theater_attempted||expansion_attempted||regroup_attempted','Order::Regroup{q} => (0,actor.native,0,q.post.cell.0,None)'])
    require(writer,['long_game::project(me,st.delegation','long_game::admit(me,self.delegation,ledger,q',
        'Request::Regroup{q} if AUTONOMOUS&&self.combat&&q.actor.id==id&&q.actor.ty==t',
        'self.observed_long_game,self.observed_theater','Order::move_to(&units,Cell(q.post.cell.0))',
        'let panel_phase=AUTONOMOUS&&!tactical','!matches!(auxiliary.defense,Line::Ready(_))',
        '!panel_attempt','&session.runtime.long_game_ability_avoid(now)',
        'theater_priority.extend(session.runtime.long_game_priority())','for id in session.runtime.long_game_priority()',
        'ability::avoids(&self.ability_hazards,u,*cmd)','skylyn long-game tick=','skylyn regroup-witness sent='])
    require(read('src/ra2/runtime/aux_production.rs'),['pub long_game:Option<super::long_game::Frame>'])
    require(read('src/ra2/runtime/service.rs'),['let target=if self.conserve_extra_miner(f){target.min(bays.max(2))}else{target}',
        'if (miners().next().is_none()','self.recover_miner(f,d,sink)'])
    require(read('src/ra2/runtime/economy_ops.rs'),['self.wallet_net_delta(f.now).is_some_and(|d|d<0)','base.max((f.cash.max(0)/8).min(1000))'])
    require(read('src/ra2/runtime/campaign.rs'),['const RECHECK_AGE:Tick=1200','const MAX_RECHECK:usize=64',
        'self.rechecks.insert(post.cell,Recheck','source_seen:m.seen','if complete{','!shared.iter().take(48).any(|p|*p==m.sight.contact.at)',
        'now-s.checked>=RECHECK_AGE','now-s.source_seen<STATIC_AGE','self.rechecks.remove(&s.contact.at.cell)',
        '!super::long_game::near(&recent,p)&&!super::long_game::near(&peers,p)'])
    require(read('src/ra2/runtime/front/formation.rs'),['self.shared_sight.iter().any(|p|p.cell==r.post.cell)',
        'long_game::near(&self.shared_sight,post)','long_game::near(&self.peer_claims,post)'])
    require(read('src/ra2/runtime/front/engagement.rs'),['state.board.shared_recon(shared_sight,peer_claims)'])
    require(read('adapters/shared/host/front.rs'),['client::get(Cell(cell.0),Prop::Revealed)==Ok(1)','client::get(Cell(cell.0),Prop::Obstructed).is_ok()'])
    require(read('src/ra2/runtime/mobility.rs'),['.chain(self.long_game_sea_avoid(now)).collect()'])
    require(read('adapters/shared/host/ability.rs'),['q.kind==Kind::Reveal&&!proof.unseen.iter().any','!f.reveal_probe.is_empty()&&f.reveal_probe.iter().all',
        'Request::Regroup{q}=>q.post'])
    require(read('src/ra2/runtime/recovery.rs'),['std::mem::take(&mut self.long_game.coverage)','self.long_game.coverage=suspended.long_game_coverage'])
    require(read('adapters/vera20k-copilot/src/lib.rs'),['observed_long_game:None'])

    props=set(re.findall(r'pub const (\w+): Prop = Prop\(',read('migration2/reference/sdk/src/props.rs')))
    used=set(re.findall(r'Prop::(\w+)',host));assert used<=props,used-props
    tests=re.findall(r'#\[test\]\s*fn\s+(\w+)',read('tests/runtime_m19.rs'));assert len(tests)==27,tests
    assert sha(a.sdk.read_bytes())=='394ed9b14a49e972b302f8c11f923cdd1c07d8f867e4b1ea0c9995598726b394'
    assert sha(a.engine.read_bytes())=='57921799dd2f3633ec79bf5ec007cc4eb9f3f4dd4da4023a9f8b69080ad0e6e8'
    with zipfile.ZipFile(a.sdk) as z:
        for x in ['src/props.rs','src/lib.rs','src/sys.rs','src/triggers.rs','src/client.rs','Cargo.toml']:
            assert z.read('wasm-sdk-main/rust/vera20k-sdk/'+x)==(ROOT/'migration2/reference/sdk'/x).read_bytes()
    refs={
        'src/sim/ext_modules/cells.rs':['"Ore" =>','crate::map::tiberium_cell::tiberium_value','"Revealed" => match self.viewpoint(view)',
            'self.fog.shows_objects_to(house, x, y, false, Some(terrain))','"Obstructed" =>','"BridgeDeck" =>','get_zone_id_native'],
        'src/sim/ext_modules/client_reads.rs':['const OWN_CELL: &[&str] = &["Revealed", "Placeable"]','fn cell_read(',
            'name.starts_with("Zone.")','view.cell_in_sight(x, y)','Ok(HIDDEN)'],
        'src/sim/ext_modules/orders.rs':['(0, Target::Cell(x, y), _) => C::Move(x, y)','C::Move(x, y) => each'],
        'src/sim/ext_modules/props.rs':['"Destination" => match entity.navigation.nav_com()','"Target" => match self.entities.attack_target_of(id)','"PassengerCount" =>'],
    }
    witnesses={}
    with zipfile.ZipFile(a.engine) as z:
        for name,terms in refs.items():
            raw=z.read('vera20k-main/'+name);lines=raw.decode().splitlines()
            require('\n'.join(lines),terms)
            witnesses[name]={'sha256':sha(raw),'anchors':{k:[i for i,v in enumerate(lines,1) if k in v] for k in terms}}
    print(json.dumps({'scope':'S0 only','sdk_sha256':sha(a.sdk.read_bytes()),'engine_sha256':sha(a.engine.read_bytes()),
        'native_witnesses':witnesses,'new_rust_fixtures_not_executed':tests,
        'caps':{'bays':8,'ore_panel_cells':[8,24],'positive_shared_sight':256,'shared_sight_per_callback':48,
            'old_site_rechecks':64,'regroup_active':1,'regroup_leg_cells':4},
        'limits':['not global ore, not earned income','not map-wide sight or kill/defeat attribution',
            'not full pathfinding or mandatory retreat of moving actors','reversible coordinate coverage only on seat suspension',
            'no Rust compilation or native gameplay'],'s1':'NOT_RUN','s2':'NOT_RUN','s3':'NOT_RUN'},ensure_ascii=False,indent=2))
if __name__=='__main__':main()
