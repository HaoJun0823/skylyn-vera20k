// Node 24, SDK 83628381. Synthetic client host, no game simulation.
const mod = new WebAssembly.Module(require('fs').readFileSync(process.argv[2]));
const me=1n<<47n, unit=71n, cell=x=>(2n<<48n)|(BigInt(x)<<16n)|10n;
const keys=['SkyLynMoveProbe','SkyLynCancelProbe','SkyLynGroupScope','SkyLynOpening','SkyLynEconomy','SkyLynReinforce','SkyLynFront'];
for(const scenario of ['idle','move','multi','disabled','cancel','manual','grouped','toggle','refuse','stuck']){
 let t=0, position=cell(10), calls=[], messages=[], reads=0;
 const mem=()=>new DataView(w.memory.buffer), str=(p,n)=>Buffer.from(w.memory.buffer,p,n).toString();
 const host={client_name_of(){return 2},client_rules_get(){return 2},
  client_frame:()=>t,client_budget_left:()=>500000,
  client_log(p,n){messages.push(str(p,n))},
  client_lookup(k,p,n,out){const id=keys.indexOf(str(p,n)); if(id<0)throw Error(str(p,n));mem().setInt32(out,id+1,true);return 0},
  client_action(k,r,p,n){const m=mem();messages.push(str(m.getInt32(p+56,true),m.getInt32(p+60,true)));return 0},
  client_get(r,k,out){
    reads++;
    const value=({170:me,171:0,227:scenario==='disabled'?0:1,87:0,31:1,1:me,239:1,5:100,
        186:['toggle','grouped'].includes(scenario)?2:-1,0:(1n<<48n)|7n,2:1,117:6,9:r===unit?position:cell(15)})[k];
    if(value===undefined)throw Error(k);
    mem().setBigInt64(out,BigInt(value),true);return 0
  },
  client_find(q,n,out,cap,res){const m=mem();m.setBigInt64(out,unit,true);m.setBigInt64(out+8,unit+1n,true);
    m.setInt32(res,scenario==='multi'?2:1,true);m.setBigInt64(res+8,0n,true);return 0},
  client_send_order(p,n){const m=mem();calls.push([t,m.getInt32(p,true),m.getInt32(p+4,true),m.getBigInt64(p+8,true).toString(),Number(m.getBigInt64(p+24,true))]);return scenario==='refuse'?3:0}
 };
 const w=new WebAssembly.Instance(mod,{'vera:client@1.0':host}).exports;
 function event(id){
  const m=mem(); new Uint8Array(w.memory.buffer,8,160).fill(0);
  m.setInt32(8,id?2:7,true);m.setInt32(24,id,true);
  if(!id){m.setInt32(32,40,true);m.setInt32(36,120,true);m.setInt32(44,1016,true);m.setBigInt64(64,unit,true);m.setBigInt64(80,me,true)}
  w.client_on_events(8,1)
 }
 w.client_on_start();
 if(scenario==='toggle')event(3);
 if(scenario!=='idle')event(1);
 if(scenario==='cancel')event(2);
 if(scenario==='manual')event(0);
 for(t=1;t<=600;t++){
   if(t===2 && ['move','toggle'].includes(scenario))position=cell(15);
   w.client_on_render(0.016,0)
 }
 const expected=scenario==='refuse'?6:['move','toggle','stuck'].includes(scenario)?1:0;
 if(calls.length!==expected || calls.some((c,i)=>c.join()!==[1+i*30,0,1,cell(15).toString(),71].join())) throw Error('unexpected order in '+scenario);
 if((scenario==='idle' && reads!==0) || (['move','toggle'].includes(scenario) && !messages.at(-1).includes('destination reached'))) throw Error(scenario);
 console.log(JSON.stringify({scenario,reads,orders:calls.length,first:calls[0],messages:messages.slice(4,7),last:messages.at(-1)}));
}