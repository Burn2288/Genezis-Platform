// Offline, synthetic route and catalog checks. No browser cookies or network.
import {build} from "esbuild";
import {strict as assert} from "node:assert";
import {createRequire} from "node:module";
import {createElement} from "react";
import {renderToStaticMarkup} from "react-dom/server";
const require=createRequire(import.meta.url);
const built=await build({
  stdin:{contents:`
    export * from "./src/router";
    export {CommandCatalog} from "./src/components/CommandCatalog";
    export {toggleBuiltin} from "./src/api/ftCommands";
  `,resolveDir:process.cwd()},
  bundle:true,write:false,platform:"node",format:"cjs",jsx:"automatic",
  external:["react","react/jsx-runtime"],loader:{".css":"empty"},
  plugins:[{name:"isolated",setup(b){
    b.onResolve({filter:/^\.\/ftRequest$/},()=>({path:"test",namespace:"fake"}));
    b.onLoad({filter:/.*/,namespace:"fake"},()=>({contents:"export const ftRequest=(...args)=>globalThis.fixture(...args)"}));
  }}],
});
const api={};
new Function("module","require",built.outputFiles[0].text)(api,require);
const {routeToPath,parseRoutePath,CommandCatalog,toggleBuiltin}=api.exports;
for(const section of ["bots","groups","commands","journal"]){
  const path=routeToPath({kind:"setup",section});
  assert.equal(parseRoutePath(path).section,section);
}
assert.equal(parseRoutePath("/app/setup/other").kind,"unknown");
const items="ban unban mute unmute warn unwarn warns kick del info rules help report admins stats pin unpin".split(" ")
  .map(name=>({name,enabled:false,version:0,custom:false,last:null,rules:null}));
const html=renderToStaticMarkup(createElement(CommandCatalog,{items,reports:[],locked:false,group:"Synthetic",toggle(){}}));
assert.equal(html.match(/role="switch"/g)?.length,17);
assert(!html.includes('aria-checked="true"'));
assert(!html.includes('aria-label="/slowmode"'));
const target={project_id:"p",binding_id:"b",resource_id:"g"};
const item=items.find(i=>i.name==="help");
const saved={...item,version:1,enabled:true};
for(const stale of [true,false]){
  let reads=0;
  globalThis.fixture=async(endpoint,q)=>{
    assert.equal(endpoint,"commands");
    assert.equal(q.resource_id,"g");
    if(!reads){assert.equal(q.name,"builtin:help");assert.equal(q.expected_version,0)}
    else assert.equal(q.op,"list");
    reads++;
    return {...target,commands:[],history:[],operations:[],catalog:{items:[stale&&reads>1?item:saved],reports:[]}};
  };
  const result=toggleBuiltin(target,{op:"toggle",item},new AbortController().signal);
  if(stale)await assert.rejects(result);
  else assert.equal((await result).catalog.items[0].enabled,true);
  assert.equal(reads,2);
}
delete globalThis.fixture;
console.log("R8.5 S3 routes, 17 switches, stale and confirmed reads passed");
