"""WASM32 function signatures of frozen SDK imports + guest callback exports.

Not a bytecode validator or emulator; successful Cargo builds and engine
validation remain separate gates. Reject unexpected imports and imported
callbacks; validate actual export indices, not just names.
"""
import re
from m10_acceptance import Reader, SDK, inspect_wasm
VAL = {"i32":0x7f,"i64":0x7e,"f32":0x7d,"f64":0x7c}
TYPES = set(VAL.values()) | {0x7b,0x70,0x6f}
CALLBACKS={
    "vera:sim@1.0":{"on_frame":((),()),"on_events":((0x7f,0x7f),())},
    "vera:client@1.0":{"client_on_start":((),()),"client_on_render":((0x7d,0x7d),()),
                       "client_on_events":((0x7f,0x7f),())},
}
def sdk_signatures(world):
    code=SDK.read_text()
    match=re.search(r'\#\[link\(wasm_import_module = "'+re.escape(world)+r'"\)\]\s*unsafe extern "C" \{(.*?)\n\}',code,re.S)
    if not match:raise ValueError("unknown SDK world")
    def typ(t):
        t=t.strip()
        if t.startswith(("*const ","*mut ")):return VAL["i32"]
        if t not in VAL:raise ValueError("unrecognized SDK ABI type "+t)
        return VAL[t]
    out={}
    block=match.group(1)
    for fn,args,ret in re.findall(r"pub fn (\w+)\((.*?)\)\s*(?:->\s*(\w+))?\s*;",block,re.S):
        if fn in out:raise ValueError("duplicate SDK function")
        out[fn]=(tuple(typ(p.split(":",1)[1]) for p in args.split(",") if p.strip()),(typ(ret),) if ret else ())
    if not out or set(out)!=set(re.findall(r"pub fn (\w+)\(",block)):
        raise ValueError("incomplete SDK signature extraction")
    return out
def inspect_full(data,world,required_exports):
    abi=sdk_signatures(world)
    report=inspect_wasm(data,world,required_exports,abi)
    r=Reader(data);r.take(8)
    types=[];imported=[];defined=[];exports={};memories=0;code_count=None;seen=set()
    def vec(s):
        vals=tuple(s.byte() for _ in range(s.u32()))
        if not set(vals)<=TYPES:raise ValueError("unknown WASM value type")
        return vals
    while not r.done():
        tag=r.byte();s=Reader(r.take(r.u32()))
        if tag not in (1,2,3,5,7,10):continue
        if tag in seen:raise ValueError("duplicate WASM section")
        seen.add(tag)
        count=s.u32()
        for _ in range(count):
            if tag==1:
                if s.byte()!=0x60:raise ValueError("non-function WASM type")
                types.append((vec(s),vec(s)))
            elif tag==2:
                mod,n,kind=s.name(),s.name(),s.byte();idx=s.u32()
                if kind!=0 or mod!=world or idx>=len(types) or types[idx]!=abi.get(n):
                    raise ValueError("import signature mismatch: "+n)
                imported.append((n,idx))
            elif tag==3:
                idx=s.u32()
                if idx>=len(types):raise ValueError("invalid defined function type index")
                defined.append(idx)
            elif tag==5:
                flags=s.u32()
                if flags not in (0,1):raise ValueError("unsupported non-WASM32 memory")
                minimum=s.u32()
                if flags==1 and s.u32()<minimum:raise ValueError("invalid memory limit")
                memories+=1
            elif tag==7:
                name=s.name();kind=s.byte();idx=s.u32()
                exports[name]=(kind,idx)
            elif tag==10:
                s.take(s.u32()) # bodies are validated by compiler/engine
        if tag==10:code_count=count
        if not s.done():raise ValueError("trailing ABI section bytes")
    if len(defined)!=code_count:raise ValueError("function/code count mismatch")
    if exports["memory"][1]>=memories:raise ValueError("invalid exported memory index")
    indices=[idx for _,idx in imported]+defined
    signatures={}
    for name in required_exports:
        kind,idx=exports[name]
        if kind!=0 or idx<len(imported) or idx>=len(indices) or types[indices[idx]]!=CALLBACKS[world].get(name):
            raise ValueError("callback signature/index mismatch: "+name)
        signatures[name]=types[indices[idx]]
    report["import_signatures"]={n:types[i] for n,i in imported}
    report["callback_signatures"]=signatures
    return report
