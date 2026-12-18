#!/usr/bin/env python3
"""M18 source/provenance gates only. Rust compilation and gameplay are not inferred."""
import argparse,hashlib,json,re,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def read(p):return (ROOT/p).read_text(encoding='utf-8')
def sha(b):return hashlib.sha256(b).hexdigest()
def require(s,terms):
    for v in terms:assert v in s,v
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sdk',type=Path,required=True)
    parser.add_argument('--engine',type=Path,required=True)
    a=parser.parse_args()
    policy=read('src/ra2/runtime/ability.rs')
    model=read('src/ra2/runtime/ability/area.rs')
    host=read('adapters/shared/host/ability.rs')
    area=read('adapters/shared/host/ability/area.rs')
    writer=read('adapters/shared/host.rs')
    runtime=read('src/ra2/runtime.rs')
    require(policy,['pub mod area','f.own_pages==0','theater.contacts.contains(&self.threat)','frame.proof.as_ref()',
        'self.ability.observe(frame,now)','self.core_previous.clear()',
        'self.ability_protected()','specialist.target:{}','declining.contains(&q.core.id)','old.hp>h.hp',
        'now-*at<=180','self.spending_quarantined(f)','self.strategy.recovery_spending()','self.last_miner_reserve(f)',
        'self.cash_cushion(f)','saturating_sub(self.committed_for(f))','debit.saturating_add(3000)',
        'p.event.is_some_and(|t|now>t)','self.gateway.effect(scope,p.task,&order,now)','self.gateway.time_out(scope)',
        'self.gateway.submit_guarded(scope','arrivals_tracked:baseline.is_some()','q.kind==Kind::Delivery&&baseline.is_none()',
        'w.until=w.launched.saturating_add(w.until)','h.radius.saturating_add(p.profile.guard)','self.ability.hazards.push(Hazard',
        'self.ability.pending=Some(Pending','self.ability.watches.len()>=4','self.outcomes.len()>16'])
    require(model,['self.own.len()<=384','self.rows.len()<=128','self.visible_complete','f.own_types.iter().copied().collect()',
        'r.side!=Side::Enemy||protected.contains(&r.raw)','resolve(raw,cell).is_none_or','r.hp==q.threat.hp',
        'Kind::Mutator','Kind::Dominator','Kind::Curtain','r.class!=Class::Vehicle||!r.mech','pressure==0',
        'r.hp.saturating_mul(5)>r.strength','Kind::Reveal','self.unseen.len()>8','Kind::Delivery','self.profile.valid()',
        'now<=self.launched||now>self.until','s.arrivals_complete','self.before.contains(&a.raw)',
        'counts.get(&ty).copied()==Some(usize::from(n))','c.hp>0&&c.hp<r.hp','Effect::LocalDamageObserved',
        'Effect::VisibilityGain','Effect::MatchedArrival','Effect::LocalArrivalObserved','Effect::StormObserved'])
    assert not re.search(r'\b(client::|vera20k_sdk::|Command::)',policy+model)
    require(area,['"multimissile"=>Kind::Missile','"lightningstorm"=>Kind::Storm','"geneticconverter"=>Kind::Mutator',
        '"psychicdominator"=>Kind::Dominator','"ironcurtain"=>Kind::Curtain','"forceshield"=>Kind::Shield',
        '"psychicreveal"=>Kind::Reveal','"unitdelivery"=>Kind::Delivery','"Money.Amount",0,-10_000,0',
        '"PreClick","PostClick"','"SW.Range","SW.Warhead","SW.Damage"','Prop::CellSpread','"RadDurationMultiple"',
        '"LightningStormMaxConcurrent"','"MutateExplosionWarhead"','"DominatorCaptureRange"','"IronCurtainDuration"',
        '"ForceShieldBlackoutDuration"','"PsychicRevealRadius"','"Deliver.Types"','"Deliver.Owner"','"Invoker"',
        'client::get(u,Prop::PassengerCount)==Ok(0)','"Organic",false','"IronCurtain.Effect"','Prop::OnBridge',
        'Find::objects().seen_by(me).where_prop(Prop::Visible,Op::Eq,1)','Prop::Relation','Relation::Enemy',
        'client::get(u,Prop::Owner)!=Ok(me.0)','Prop::Target','Prop::Destination','Prop::IonStormActive',
        'positions(me,own,FLOOR)','position(me,o.id,o.ty)!=Some(*o)','row(me,grant,r.raw,r.own,blocked)!=Some(*r)',
        'clear_3x3','delivery_apron','Prop::Revealed)==Ok(0)'])
    # Foreign dynamic actor reads must stay in the explicitly own-only helpers.
    row=area.split('fn row(',1)[1].split('fn visible_rows(',1)[0]
    assert 'Prop::Destination' not in row and 'Prop::Target' not in row
    assert 'let attacking=mech&&' in row and 'let mech=side==Side::Own&&' in row
    require(host,['area::candidate','area::samples','area::health','area::admit','area::profile',
        'Find::super_weapons().owned_by(me)','Find::objects().owned_by(me),4','f.arrival_baseline',
        'f.charge.contains(&ready)','charge(me,q.raw,q.ty)!=Some(ready)','pub(super) fn avoids',
        'h.conflicts(from,to)','Request::Place(_,c)|Request::PlaceDefense','Request::Mobility'])
    require(writer,['ability::project(me,st.delegation','&session.runtime.ability_watches()','ability::admit(me,self.delegation',
        'ability::debit(q,self.observed_ability)','ability::avoids(&self.ability_hazards,u,*cmd)',
        'Order::launch_super_weapon(TypeRef(q.ty),Cell(q.target.cell.0))','skylyn ability-witness'])
    assert runtime.count('.saturating_add(self.ability.reserved())')==2
    require(read('adapters/vera20k-copilot/src/lib.rs'),['observed_ability:None','ability_hazards:Vec::new()'])
    props=set(re.findall(r'pub const (\w+): Prop = Prop\(',read('migration2/reference/sdk/src/props.rs')))
    used=set(re.findall(r'Prop::(\w+)',host+area))
    assert used<=props,used-props
    tests=len(re.findall(r'#\[test\]',read('tests/runtime_m18.rs')))
    assert tests==21,tests
    assert sha(a.sdk.read_bytes())=='394ed9b14a49e972b302f8c11f923cdd1c07d8f867e4b1ea0c9995598726b394'
    assert sha(a.engine.read_bytes())=='57921799dd2f3633ec79bf5ec007cc4eb9f3f4dd4da4023a9f8b69080ad0e6e8'
    with zipfile.ZipFile(a.sdk) as z:
        for f in ['src/props.rs','src/lib.rs','src/sys.rs','src/triggers.rs','Cargo.toml']:
            assert z.read('wasm-sdk-main/rust/vera20k-sdk/'+f)==(ROOT/'migration2/reference/sdk'/f).read_bytes()
    refs={
        'src/sim/ext_modules/supers.rs':['granted Supers only','"ChargePercent" if ready => 100','_ => return (0, Status::Unsupported)'],
        'src/sim/ext_modules/orders.rs':['(19, Target::Cell(x, y), Some(id)) => C::LaunchSuperWeapon'],
        'src/sim/ext_modules/mod.rs':['fn find_objects','store.owned_ids(owner, category)','store.iter_sorted_from(after)'],
        'src/sim/ext_modules/props.rs':['"CellSpread" => (warhead.cell_spread_f64 * 256.0) as i64','"Target" => match self.entities.attack_target_of(id)','"Destination" => match entity.navigation.nav_com()'],
        'src/sim/ext_modules/cells.rs':['self.fog.shows_objects_to(house, x, y, false, Some(terrain))','"IonStormActive" => i64::from'],
        'src/sim/superweapon/fire.rs':['raise_module_super_weapon_launched','if launched_by.is_some()','after success'],
        'src/sim/superweapon/money.rs':['can_transact(houses, owner, sw.money_amount)','transact_money(houses, owner, sw.money_amount)'],
        'src/sim/superweapon/nuke.rs':['launch_nuke_payload_at_cell','NukePayload'],
        'src/sim/superweapon/lightning_storm.rs':['let half = rules.general.lightning_cell_spread >> 1'],
        'src/sim/superweapon/genetic_converter.rs':['MUTATE_EXPLOSION_DAMAGE: i32 = 10_000','native_cells_3x3','MutateExplosionWarhead'],
        'src/sim/superweapon/psychic_dominator.rs':['general.dominator_capture_range.clamp','dominator_damage'],
        'src/sim/superweapon/iron_curtain.rs':['native_cells_3x3','Organic type','receives its Strength'],
        'src/sim/superweapon/force_shield.rs':['start_blackout(frame, general.force_shield_blackout_duration)','general.force_shield_radius'],
        'src/sim/superweapon/psychic_reveal.rs':['psychic_reveal_radius','range_or_radius'],
        'src/sim/superweapon/unit_delivery.rs':['DeliveryOwner::Invoker','rules.ares_form()','!sw.use_charge_drain','sw.unit_delivery.as_ref()'],
        'src/sim/superweapon/two_stage.rs':['one-use selections','paid_selection','ticket.destination'],
        'src/rules/superweapon_type.rs':['"unitdelivery" if ares','Deliver.Types','SW.Deferment'],
        'src/rules/ruleset/general.rs':['LightningCellSpread','DominatorCaptureRange','IronCurtainDuration','ForceShieldBlackoutDuration','PsychicRevealRadius'],
        'src/rules/ruleset/sections.rs':['duration_multiple: 1','RadDurationMultiple'],
        'src/sim/radiation.rs':['effective.duration_multiple.wrapping_mul(level)','RadType='],
    }
    hashes={}
    with zipfile.ZipFile(a.engine) as z:
        for path,terms in refs.items():
            b=z.read('vera20k-main/'+path);require(b.decode(),terms);hashes[path]=sha(b)
        acl=z.read('vera20k-main/src/sim/ext_modules/client_reads.rs').decode()
        seen=set(re.findall(r'"(\w+)"',re.search(r'const SEEN_OBJECT:.*?= &\[(.*?)\];',acl,re.S).group(1)))
        assert {'Owner','Type','Category','Health','Cell','OnMap'}<=seen
        assert not {'Mission','Target','Destination','Ammo','PassengerCount'}&seen
        supers=z.read('vera20k-main/src/sim/ext_modules/supers.rs').decode()
        props_live=supers.split('pub(super) fn super_weapon_property',1)[1].split('impl Host',1)[0]
        for unsupported in ['"SourceCell"','"SelectedCell"','"PaidSequence"','"InvulnerabilityRemaining"']:
            assert unsupported not in props_live
    print(json.dumps({'scope':'S0 source/provenance only; no Rust/native execution',
        'sdk_zip_sha256':sha(a.sdk.read_bytes()),'engine_zip_sha256':sha(a.engine.read_bytes()),
        'native_reference_file_sha256':hashes,'sdk_properties':sorted(used),'rust_tests_written_not_run':tests,
        'area_kinds':['MultiMissile','LightningStorm','GeneticConverter','PsychicDominator','IronCurtain','ForceShield','PsychicReveal','UnitDelivery'],
        'observations':'exact launch event + later charge; independent local visibility/HP/arrival/global storm witnesses; not causal attribution',
        'caps':{'own':384,'local_visible':128,'payload':3,'watches':4,'outcomes':16,'debit':10000},
        'deferred':['two-stage ChronoSphere','HunterSeeker','IonCannon','global enemy hazard evacuation','native causal effects'],
        's1':'NOT_RUN','s2':'NOT_RUN','s3':'NOT_RUN'},ensure_ascii=False,indent=2))
if __name__=='__main__':main()
