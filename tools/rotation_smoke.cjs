// Node 24, SDK 83628381. Synthetic client host, no game simulation.
const mod = new WebAssembly.Module(require('fs').readFileSync(process.argv[2]));
const me=1n<<47n, unit=71n, cell=x=>(2n<<48n)|(BigInt(x)<<16n)|10n;
const keys=['SkyLynMoveProbe','SkyLynCancelProbe','SkyLynGroupScope','SkyLynOpening','SkyLynEconomy','SkyLynReinforce','SkyLynFront'];
for(const scenario of ['recover','blocked','selected','busy','drop','partial','manual']){
 let t=0,calls=[],messages=[],building=0,placedAt=0,assets=[2,3,4,5,6,7],queue=0,working=true,queued=0,foot=9;
 let delivered=new Map(),serial=100, scans=0;
 for(let i=100;i<101;i++)delivered.set(i,8);
 if(scenario==='old'){delivered.set(100,8);delivered.set(101,9);serial=102}

 const type=i=>i?(1n<<48n)|BigInt(i):0n;
 const mem=()=>new DataView(w.memory.buffer), str=(p,n)=>Buffer.from(w.memory.buffer,p,n).toString();
 function write(s,p,n,l){if(!s)return 2;const b=Buffer.from(s);if(b.length>n)return 3;new Uint8Array(w.memory.buffer,p,n).set(b);mem().setInt32(l,b.length,true);return 0}
 const host={
 client_frame:()=>t,client_budget_left:()=>500000,
 client_log(p,n){messages.push(str(p,n))},
 client_lookup(k,p,n,o){let s=str(p,n);let id=s==='gun'?1:s==='yard'?2:keys.indexOf(s)+1;if(!id)throw Error(s);mem().setInt32(o,id,true);return 0},
 client_name_of(k,id,p,n,l){return write(['','maker','yard','power','barracks','refinery','factory','miner','tank','rifle'][id],p,n,l)},
 client_rules_get(s,n,k,a,p,b,l){let v=({'tank.SpeedType':'Track','tank.MovementZone':'Crusher','tank.Primary':'gun','rifle.Primary':'gun','miner.Harvester':'yes','miner.MovementZone':'Crusher','maker.DeploysInto':'yard','yard.ConstructionYard':'yes','refinery.Refinery':'yes','barracks.Factory':'InfantryType','factory.Factory':'UnitType'})[str(s,n)+'.'+str(k,a)];return write(v,p,b,l)},
 client_action(k,r,p,n){const m=mem();messages.push(str(m.getInt32(p+56,true),m.getInt32(p+60,true)));return 0},
 client_get(r,k,out){
 let id=Number(r)-70;
 let v=({170:me,171:0,227:scenario==='disabled'?0:1,87:0,1:me,239:1,5:r===100n?(t<16?100:scenario==="drop"?80:t>=46?95:50):100,96:1,174:1,186:scenario==='group'&&id>=30?1:-1,0:type(delivered.get(Number(r))??id),2:r===200n?(scenario==='wave'?3:1):r===type(9)?0:r===type(7)||r===type(8)?1:3,197:type(foot),199:foot&&t-queued>=30?1:0,200:foot?1:0,102:50,103:20,106:1024,130:0,9:r===100n?cell(t>=31?20:24):r===200n?cell(scenario==="wave"?80:30):cell(10+id),189:type(building),191:building&&t-placedAt>=30?1:0,192:building?1:0,201:type(queue),203:queue&&t-queued>=30?1:0,204:queue?1:0,17:scenario==='cargo'?4:0,183:0,95:scenario==='fog'?0:100,226:scenario==="blocked"?1:0,242:0,214:scenario==='zone'&&r===cell(22)?2:1,82:scenario==='budget'?999:10000,26:0,181:0,12:r===77n?10:t>=16&&t<31?(scenario==='busy'?2:29):5,117:6,31:scenario==='selected'&&t>=16?1:0,19:scenario==='passengers'?1:0,241:0,184:0,124:r===type(3)?100:0,116:500})[k];
 if(v===undefined)throw Error(k);mem().setBigInt64(out,BigInt(v),true);return 0},
 client_find(q,n,out,cap,res){const m=mem();
 let a=({0:[...assets.map(i=>BigInt(i+70)),...Array.from(delivered.keys(),BigInt)],2:[cell(building?10+building:22)],3:[7,8,9].map(type)})[m.getInt32(q,true)];
 if(m.getInt32(q,true)===0&&m.getBigInt64(q+32,true)===0n){
 const clauses=new Map();for(let i=0;i<m.getInt32(q+56,true);i++)clauses.set(m.getInt32(q+68+16*i,true),m.getBigInt64(q+72+16*i,true));
 if(clauses.get(32)!==2n||clauses.get(156)!==1n)throw Error('visibility');
 const cursor=m.getBigInt64(q+48,true);
 scans++;a=cursor!==0n&&cursor!==200n||t>=31&&t<106||scenario==='hidden'||(scenario==='changed'&&scans>1)?[]:[200n]}
 a.forEach((v,i)=>m.setBigInt64(out+i*8,v,true));m.setInt32(res,a.length,true);m.setBigInt64(res+8,scenario==='partial'&&m.getBigInt64(q+32,true)===0n&&m.getInt32(q,true)===0?m.getBigInt64(q+48,true)+1n:0n,true);return 0},
 client_send_order(p,n){let m=mem(),op=m.getInt32(p,true),v=Number(m.getBigInt64(p+16,true)&0xffffn);
 if(m.getBigInt64(p+8,true)!==cell(op===4?30:20))throw Error(op);calls.push(op);return 0}
 };
 const w=new WebAssembly.Instance(mod,{'vera:client@1.0':host}).exports;
 function event(id){
  const m=mem(); new Uint8Array(w.memory.buffer,8,160).fill(0);
  m.setInt32(8,id?2:7,true);m.setInt32(24,id,true);
  if(!id){m.setInt32(32,40,true);m.setInt32(36,120,true);m.setInt32(44,1016,true);m.setBigInt64(64,unit,true);m.setBigInt64(80,me,true)}
  w.client_on_events(8,1)
 }
 w.client_on_start();

 event(scenario==="production"?6:7);
 for(t=1;t<=151;t++){
 if(t===2 && scenario==='manual')event(0);
 if(t===2 && scenario==='withdraw')assets=assets.filter(i=>i!==6);
 if(t===700 && scenario==='loss')delivered.delete(100);
 w.client_on_render(0.016,0)
 }
 console.log(scenario,JSON.stringify(calls), messages.at(-1));
 if(scenario==='recover')require('assert').deepStrictEqual(calls,[4,0,4]);else if(scenario==='drop')require('assert').deepStrictEqual(calls,[4,0]);else require('assert').ok(!calls.includes(0));
}