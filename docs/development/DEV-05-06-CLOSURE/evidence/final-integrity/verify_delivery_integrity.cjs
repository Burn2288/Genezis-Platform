
const {spawnSync}=require("node:child_process"),{createHash}=require("node:crypto"),{strict:a}=require("node:assert");
const p=require("node:path"),repo=p.resolve(".dev01-checkout").replaceAll("\\","/");
const git=(args,opt={})=>{const r=spawnSync("git",["-c","safe.directory="+repo,"-c","core.longpaths=true","-C",repo,...args],{maxBuffer:512*1024*1024,...opt});a.equal(r.status,0,r.error?.message||r.stderr?.toString());return r.stdout};
const x=process.argv[2],d=process.argv[3],stage=process.argv[4],dir="docs/development/DEV-06/",ev=dir+"evidence/final/";
const tree=c=>new Map(git(["ls-tree","-rz",c]).toString().split("\0").filter(Boolean).map(l=>{let i=l.indexOf("\t");return[l.slice(i+1),l.slice(0,i)]}));
const sw=tree(x),dw=tree(d),show=(c,f)=>git(["show",c+":"+f]),parse=(c,f)=>JSON.parse(show(c,f)),sha=b=>createHash("sha256").update(b).digest("hex");
for(const[f,m]of sw)a.equal(dw.get(f),m,f);
const paths=parse(x,dir+"evidence/artifact_paths.json").final_paths,extra=stage==="handoff"?[dir+"HANDOFF.md",dir+"RESULT.json"]:[];
for (const path of paths) a.ok(dw.has(path),path);
const objects=new Map([...dw.values()].map(v=>[v.split(" ")[2],null])),ids=[...objects.keys()];
for(let i=0;i<ids.length;i+=200){const chunk=ids.slice(i,i+200),buf=git(["cat-file","--batch"],{input:chunk.join("\n")+"\n"});let at=0;for(const id of chunk){let end=buf.indexOf(10,at),size=Number(buf.toString("ascii",at,end).split(" ")[2]),b=buf.subarray(end+1,end+size+1);objects.set(id,{size,sha:sha(b)});at=end+size+2;}}
const obj=(t,f)=>{a.ok(t.has(f),f);return objects.get(t.get(f).split(" ")[2])};
const r=parse(d,ev+"RESULT.json");a.equal(r.status,"S5_DEV06_ENGINEERING_CHECKS_COMPLETE");a.equal(r.source_sha,x);a.equal(r.source_tree,git(["rev-parse",x+"^{tree}"]).toString().trim());
a.equal(r.production_ready,false);a.equal(r.authority_ports,"UNAVAILABLE");a.deepEqual(r.missing_allowlisted_outputs,[]);
a.equal(r.source_entries_verified,sw.size);
const inputs=parse(d,ev+"SOURCE_INPUTS.json");a.equal(inputs.length,sw.size);a.equal(new Set(inputs.map(v=>v.path)).size,sw.size);
for(const v of inputs){const m=sw.get(v.path).split(" ");a.equal(v.mode,m[0],v.path);a.equal(v.type,m[1]);a.equal(v.git_blob,m[2]);a.equal(v.sha256,obj(sw,v.path).sha,v.path);}
for(const[f,h]of Object.entries(r.checker_inputs))a.equal(obj(sw,f).sha,h,f);
a.deepEqual(Object.keys(r.output_hashes).sort(),paths.filter(f=>f!==ev+"RESULT.json").map(f=>f.slice(ev.length)).sort());
for(const[f,h]of Object.entries(r.output_hashes))a.equal(obj(dw,ev+f).sha,h,f);
for(const s of r.steps){a.equal(s.actual_exit,s.expected_exit,s.id);for(const stream of ["stdout","stderr"])a.equal(s[stream+"_sha256"],obj(dw,ev+"logs/"+s.id+"."+stream+".txt").sha);}
a.equal(r.rust_tests.accepted209_verified,209);a.deepEqual(r.isolated_executions,{resolver:1,ttl:1,startup:5,ready:false});
const rows=parse(d,ev+"REQUIREMENTS_RESULTS.json");a.equal(rows.length,35);for(const row of rows)a.equal(row.actual,"PASS",row.id);
const startup=parse(d,ev+"startup/RESULT.json");a.equal(startup.status,"REAL_INSTALLED_STARTUP_CASES_COMPLETE");a.equal(startup.cases.length,5);for(const c of startup.cases){a.equal(c.ready,false);}
const secrets=parse(d,ev+"secrets/RESULT.json");a.equal(secrets.status,"REAL_UID10001_RESOLVER_COMPONENT_PASS");a.equal(secrets.real_ttl_60_seconds,"PASS");
const legacy=parse(d,ev+"legacy/RESULT.json");a.equal(legacy.audit9.mismatch_ids.length,0);a.equal(legacy.extra_controls.mismatch_ids.length,0);a.equal(legacy.clean_regression.installed_CLI.cases.length,89);
const names=parse(x,dir+"evidence/test_requirements.json").accepted209_tests;
for(const name of names)a.ok(r.rust_tests.ordinary_names.includes(name),name);

const fs=require('node:fs'),m=process.argv[5],out=process.argv[6];a.ok(m&&out,'candidate and output required');
const mw=tree(m);for(const[f,v]of sw)a.equal(mw.get(f),v,'candidate source '+f);
for(const f of paths)a.equal(mw.get(f),dw.get(f),'candidate qualified output '+f);
const allowed=['docs/development/DEV-05-06-CLOSURE/','docs/development/DEV-06/CORRECTION-R1/','docs/development/DEV-06-CORRECTION-R1/'];
const changed=[...new Set([...dw.keys(),...mw.keys()])].filter(f=>dw.get(f)!==mw.get(f));
for(const f of changed){a.ok(mw.has(f),'deletion '+f);a.ok(allowed.some(p=>f.startsWith(p)),'unreviewed candidate delta '+f);}
const count=v=>v.reduce((m,x)=>(m[x]=(m[x]||0)+1,m),{});
const raw=show(d,ev+'legacy/regression/logs/workspace_tests.stdout.txt').toString();
const passed=[...raw.matchAll(/^test (\S+) \.\.\. ok$/gm)].map(x=>x[1]);
a.equal(passed.length,254);a.deepEqual(count(passed),count(r.rust_tests.ordinary_names));
a.equal(r.rust_tests.discovered_total,257);a.equal(r.rust_tests.isolated_tests.length,3);
for(const name of r.rust_tests.isolated_tests)a.ok(!passed.includes(name));
for(const [file,name]of [['resolver.stdout.txt',r.rust_tests.isolated_tests[0]],['ttl.stdout.txt',r.rust_tests.isolated_tests[1]]]){
const names=[...show(d,ev+'secrets/'+file).toString().matchAll(/^test (\S+) \.\.\. ok$/gm)].map(x=>x[1]);a.deepEqual(names,[name]);}
for(const c of startup.cases){a.equal(c.network_calls,0);a.equal(c.write_open_attempts,0);a.equal(c.candidate_executed,false);a.equal(c.sql_executed,false);const names=[...show(d,ev+'startup/cases/'+c.case+'/stdout.txt').toString().matchAll(/^test (\S+) \.\.\. ok$/gm)].map(x=>x[1]);a.deepEqual(names,[r.rust_tests.isolated_tests[2]]);}
a.deepEqual([...new Set(rows.map(v=>v.group))].sort(),[...'ABCDEFGHIJKLMN']);
const hist=[['ec2534650b3b61b9c6fa7c281153ac7987bee980','c7b66b4970b93c7e907778cf18e05d4d1dd427c1'],['88bbec838000f2a39eebfb95d84ad554b3348327','2933bf22ee78f572cae42579d263d5e9de3740a7'],['4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d','6e463651be01d19db030affff3b3eef8b977489a']];
for(const[c,t]of hist)a.equal(git(['rev-parse',c+'^{tree}']).toString().trim(),t);
for(const c of [x,d,m])a.equal(git(['rev-parse',c+':docs/d2/v2']).toString().trim(),'edc8f929ceea476e7a3a269e6417b69d10247f5f');
a.equal(git(['rev-parse',x+'^']).toString().trim(),hist[0][0]);
const old=tree(hist[0][0]),delta=[...old.keys()].filter(f=>old.get(f)!==sw.get(f));a.deepEqual(delta,['crates/runtime/src/secret_resolver/linux/tests.rs']);
const evidenceSummary={status:'DELIVERY_INTEGRITY_VERIFIED_NOT_AUDITOR_VERDICT',source:x,source_tree:r.source_tree,delivery:d,delivery_tree:git(['rev-parse',d+'^{tree}']).toString().trim(),candidate:m,candidate_tree:git(['rev-parse',m+'^{tree}']).toString().trim(),source_entries:sw.size,delivery_entries:dw.size,candidate_entries:mw.size,source_entries_preserved:sw.size,qualified_artifacts_preserved:paths.length,output_hashes_verified:Object.keys(r.output_hashes).length,source_hashes_verified:inputs.length,ordinary_tests:passed.length,accepted_tests:209,isolated_tests:3,startup_cases:5,requirements:rows.length,legacy:r.legacy_counts,candidate_metadata_changes:changed,historical_objects_preserved:hist,D2_unchanged:true,full_CI_run:46539878509,full_CI_job:142275464716,audit2:'BLOCKED_AUDITOR_2_INDEPENDENCE',achieved_level:'NONE'};
fs.mkdirSync(out,{recursive:true});
fs.writeFileSync(p.join(out,'INTEGRITY_RESULT.json'),JSON.stringify(evidenceSummary,null,2)+'\n');
const union=[...new Set([...sw.keys(),...dw.keys(),...mw.keys()])].sort();
fs.writeFileSync(p.join(out,'FULL_TREE_MATRIX.ndjson'),union.map(path=>JSON.stringify({path,X:sw.get(path)||null,D:dw.get(path)||null,M:mw.get(path)||null})).join('\n')+'\n');
fs.writeFileSync(p.join(out,'QUALIFIED_ARTIFACT_HASHES.ndjson'),paths.map(path=>JSON.stringify({path,sha256:obj(dw,path).sha,D:dw.get(path),M:mw.get(path)})).join('\n')+'\n');
const digestManifest={};for(const file of ['INTEGRITY_RESULT.json','FULL_TREE_MATRIX.ndjson','QUALIFIED_ARTIFACT_HASHES.ndjson'])digestManifest[file]=sha(fs.readFileSync(p.join(out,file)));
fs.writeFileSync(p.join(out,'FILE_HASHES.json'),JSON.stringify(digestManifest,null,2)+'\n');
console.log(JSON.stringify({status:evidenceSummary.status,source:x,delivery:d,candidate:m,entries:union.length,qualified:paths.length,hashes:1434}));

