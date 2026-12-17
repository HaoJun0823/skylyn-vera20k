// Node 24, SDK 83628381. Synthetic client host, no game simulation.
const mod = new WebAssembly.Module(require('fs').readFileSync(process.argv[2]));
const me=1n<<47n, unit=71n, cell=x=>(2n<<48n)|(BigInt(x)<<16n)|10n;
const keys=['SkyLynMoveProbe','SkyLynCancelProbe','SkyLynGroupScope','SkyLynOpening','SkyLynEconomy','SkyLynReinforce','SkyLynFront'];
for(const scenario of ['opening','manual','busy','disabled','refuse','cancel','noeffect','foreign']){
 let t=0, calls=[], messages=[], assets=[1], queue=scenario==='busy'?3:0, queued=0;
 const type=i=>i?(1n<<48n)|BigInt(i):0n;
 const mem=()=>new DataView(w.memory.buffer), str=(p,n)=>Buffer.from(w.memory.buffer,p,n).toString();
 function write(s,p,n,l){if(!s)return 2;const b=Buffer.from(s);if(b.length>n)return 3;new Uint8Array(w.memory.buffer,p,n).set(b);mem().setInt32(l,b.length,true);return 0}
 const host={
 client_frame:()=>t,client_budget_left:()=>500000,
 client_log(p,n){messages.push(str(p,n))},
 client_lookup(k,p,n,o){let s=str(p,n);let id=s==='yard'?2:keys.indexOf(s)+1;if(!id)throw Error(s);mem().setInt32(o,id,true);return 0},
 client_name_of(k,id,p,n,l){return write(['','maker','yard','power','barracks','refinery','factory'][id],p,n,l)},
 client_rules_get(s,n,k,a,p,b,l){let v=({'maker.DeploysInto':'yard','yard.ConstructionYard':'yes','refinery.Refinery':'yes','barracks.Factory':'InfantryType','factory.Factory':'UnitType'})[str(s,n)+'.'+str(k,a)];return write(v,p,b,l)},
 client_action(k,r,p,n){const m=mem();messages.push(str(m.getInt32(p+56,true),m.getInt32(p+60,true)));return 0},
 client_get(r,k,out){
 let id=Number(r)-70;
 let v=({170:me,171:0,227:scenario==='disabled'?0:1,87:0,1:me,239:1,5:100,186:-1,0:id>0&&id<10?type(id):0n,2:r===type(1)?1:3,9:cell(10+id),189:type(queue),191:queue&&t-queued>=30?1:0,192:queue?1:0,82:10000,26:0,181:0,12:5,184:0,124:r===type(3)?100:0,116:500})[k];
 if(v===undefined)throw Error(k);mem().setBigInt64(out,BigInt(v),true);return 0},
 client_find(q,n,out,cap,res){const m=mem();
 let a=({0:assets.map(i=>BigInt(i+70)),2:[cell(10+queue)],3:[3,4,5,6].map(type)})[m.getInt32(q,true)];
 a.forEach((v,i)=>m.setBigInt64(out+i*8,v,true));m.setInt32(res,a.length,true);m.setBigInt64(res+8,0n,true);return 0},
 client_send_order(p,n){let m=mem(),op=m.getInt32(p,true),v=Number(m.getBigInt64(p+16,true)&0xffffn);
 calls.push([op,v]);if(scenario==='refuse')return 3;if(scenario==='noeffect')return 0;
 if(op===6)assets=[2];else if(op===9){queue=scenario==='foreign'?5:v;queued=t}else if(op===12&&v===queue){assets.push(v);queue=0}else throw Error(op);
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

 event(4);
 for(t=1;t<=1200;t++){
 if(t===2 && scenario==='manual')event(0);
 if(t===2 && scenario==='cancel')event(2);
 w.client_on_render(0.016,0)
 }
 console.log(scenario,JSON.stringify(calls), messages.at(-1));
 const expected=scenario==='opening'?[[6,0],[9,3],[12,3],[9,4],[12,4],[9,5],[12,5],[9,6],[12,6]]:scenario==='foreign'?[[6,0],[9,3]]:['busy','disabled'].includes(scenario)?[]:[[6,0]];
 require('assert').deepStrictEqual(calls,expected);
 if(scenario==='opening')require('assert').match(messages.at(-1),/opening complete/);
}