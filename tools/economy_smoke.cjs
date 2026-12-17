// Node 24, SDK 83628381. Synthetic client host, no game simulation.
const mod = new WebAssembly.Module(require('fs').readFileSync(process.argv[2]));
const me=1n<<47n, unit=71n, cell=x=>(2n<<48n)|(BigInt(x)<<16n)|10n;
const keys=['SkyLynMoveProbe','SkyLynCancelProbe','SkyLynGroupScope','SkyLynOpening','SkyLynEconomy','SkyLynReinforce','SkyLynFront'];
for(const scenario of ['combined','restore','idle','busy','cargo','fog','manual','group','zone','refuse','working']){
 let t=0, calls=[], messages=[], building=0,placedAt=0,assets=scenario==='combined'?[1]:[2,3,4,5,6], queue=scenario==='busy'?8:0, working=scenario==='working', queued=0;
 if(!['combined','busy','restore','refuse'].includes(scenario))assets.push(7);
 const type=i=>i?(1n<<48n)|BigInt(i):0n;
 const mem=()=>new DataView(w.memory.buffer), str=(p,n)=>Buffer.from(w.memory.buffer,p,n).toString();
 function write(s,p,n,l){if(!s)return 2;const b=Buffer.from(s);if(b.length>n)return 3;new Uint8Array(w.memory.buffer,p,n).set(b);mem().setInt32(l,b.length,true);return 0}
 const host={
 client_frame:()=>t,client_budget_left:()=>500000,
 client_log(p,n){messages.push(str(p,n))},
 client_lookup(k,p,n,o){let s=str(p,n);let id=s==='yard'?2:keys.indexOf(s)+1;if(!id)throw Error(s);mem().setInt32(o,id,true);return 0},
 client_name_of(k,id,p,n,l){return write(['','maker','yard','power','barracks','refinery','factory','miner'][id],p,n,l)},
 client_rules_get(s,n,k,a,p,b,l){let v=({'miner.Harvester':'yes','miner.MovementZone':'Crusher','maker.DeploysInto':'yard','yard.ConstructionYard':'yes','refinery.Refinery':'yes','barracks.Factory':'InfantryType','factory.Factory':'UnitType'})[str(s,n)+'.'+str(k,a)];return write(v,p,b,l)},
 client_action(k,r,p,n){const m=mem();messages.push(str(m.getInt32(p+56,true),m.getInt32(p+60,true)));return 0},
 client_get(r,k,out){
 let id=Number(r)-70;
 let v=({170:me,171:0,227:scenario==='disabled'?0:1,87:0,1:me,239:1,5:100,186:scenario==='group'&&id===7?1:-1,0:id>0&&id<10?type(id):0n,2:r===type(7)||r===type(1)?1:3,9:cell(10+id),189:type(building),191:building&&t-placedAt>=30?1:0,192:building?1:0,201:type(queue),203:queue&&t-queued>=30?1:0,204:queue?1:0,17:scenario==='cargo'?4:0,183:0,95:scenario==='fog'?0:100,226:0,242:0,214:scenario==='zone'&&r===cell(22)?2:1,82:10000,26:0,181:0,12:working?10:5,184:0,124:r===type(3)?100:0,116:500})[k];
 if(v===undefined)throw Error(k);mem().setBigInt64(out,BigInt(v),true);return 0},
 client_find(q,n,out,cap,res){const m=mem();
 let a=({0:assets.map(i=>BigInt(i+70)),2:[cell(building?10+building:22)],3:[3,4,5,6,7].map(type)})[m.getInt32(q,true)];
 a.forEach((v,i)=>m.setBigInt64(out+i*8,v,true));m.setInt32(res,a.length,true);m.setBigInt64(res+8,0n,true);return 0},
 client_send_order(p,n){let m=mem(),op=m.getInt32(p,true),v=Number(m.getBigInt64(p+16,true)&0xffffn);
 calls.push([op,v]);if(scenario==='refuse')return 3;if(scenario==='noeffect')return 0;
 if(op===6)assets=[2];else if(op===9&&v<7){building=v;placedAt=t}else if(op===12&&building===v){assets.push(v);building=0}else if(op===9&&v===7){queue=v;queued=t}else if(op===27&&v===3&&queue===7){assets.push(7);queue=0}else if(op===26&&m.getBigInt64(p+8,true)===cell(22)&&m.getBigInt64(p+24,true)===77n){working=true}else throw Error(op);
 return 0}
 };
 const w=new WebAssembly.Instance(mod,{'vera:client@1.0':host}).exports;
 function event(id){
  const m=mem(); new Uint8Array(w.memory.buffer,8,160).fill(0);
  m.setInt32(8,id?2:7,true);m.setInt32(24,id,true);
  if(!id){m.setInt32(32,40,true);m.setInt32(36,120,true);m.setInt32(44,1016,true);m.setBigInt64(64,unit,true);m.setBigInt64(80,me,true)}
  w.client_on_events(8,1)
 }
 w.client_on_start();

 event(5);
 for(t=1;t<=1200;t++){
 if(t===2 && scenario==='manual')event(0);
 if(t===2 && scenario==='cancel')event(2);
 w.client_on_render(0.016,0)
 }
 console.log(scenario,JSON.stringify(calls), messages.at(-1));
 const expected=scenario==='combined'?[[6,0],[9,3],[12,3],[9,4],[12,4],[9,5],[12,5],[9,6],[12,6],[9,7],[27,3],[26,0]]:scenario==='restore'?[[9,7],[27,3],[26,0]]:scenario==='refuse'?[[9,7]]:['idle','manual'].includes(scenario)?[[26,0]]:[];
 require('assert').deepStrictEqual(calls,expected);
 if(scenario==='opening')require('assert').match(messages.at(-1),/opening complete/);
}