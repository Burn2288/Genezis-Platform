use std::io::{self,BufRead};
use genezis_contracts::PositiveInteger;
use genezis_runtime::{effective_config::{self,EffectiveConfig,Field,ProcessMode,DependencyReference},secret_resolver::{SecretRef,RecoveryRef}};
use serde_json::{Value,json};
fn mode(v:&Value)->Option<ProcessMode> { match v.as_str() { Some("ingress")=>Some(ProcessMode::Ingress),Some("worker")=>Some(ProcessMode::Worker),Some("all")=>Some(ProcessMode::All),_=>None } }
fn load(raw:&str,m:Option<ProcessMode>)->Result<EffectiveConfig,String> { effective_config::load_effective(raw.as_bytes(),m).map_err(|e|format!("{e}")) }
fn inspect(c:&EffectiveConfig)->Value {
    let mut provenance=serde_json::Map::new();let mut kinds=serde_json::Map::new();
    for &f in Field::ALL { if let Some(p)=c.provenance(f) { provenance.insert(f.as_str().into(),json!(format!("{p:?}"))); } }
    for d in c.dependency_refs() { kinds.insert(d.field().as_str().into(),json!(match d.reference(){DependencyReference::Secret(_)=>"secret",DependencyReference::Recovery(_)=>"recovery"})); }
    json!({"accepted":true,"mode":c.process_mode().as_str(),"provenance":provenance,"dependency_kinds":kinds})
}
fn run(v:&Value)->Value {
    match v["op"].as_str().unwrap() {
        "cmp"=>{
            let a=v["a"].as_str().unwrap().parse::<PositiveInteger>().unwrap();let b=v["b"].as_str().unwrap().parse::<PositiveInteger>().unwrap();
            json!({"ord":match a.cmp(&b){std::cmp::Ordering::Less=>-1,std::cmp::Ordering::Equal=>0,std::cmp::Ordering::Greater=>1},"equal":a==b})
        },
        "effective"=>match load(v["raw"].as_str().unwrap(),mode(&v["cli_mode"])) {Ok(c)=>inspect(&c),Err(e)=>json!({"accepted":false,"error":e})},
        "diff"=>{
            let a=load(v["before"].as_str().unwrap(),None).unwrap();
            match load(v["after"].as_str().unwrap(),mode(&v["cli_mode"])) { Ok(b)=>json!({"accepted":true,"changes":a.changed_fields(&b).iter().map(|f|f.as_str()).collect::<Vec<_>>(),"inspection":inspect(&b)}),Err(e)=>json!({"accepted":false,"error":e}) }
        },
        "ref"=>{
            let raw=v["raw"].as_str().unwrap();
            let r=if v["recovery"].as_bool().unwrap(){RecoveryRef::parse(raw).map(|r|format!("{r:?}"))}else{SecretRef::parse(raw).map(|r|format!("{r:?}"))};
            match r {Ok(d)=>json!({"accepted":true,"debug":d}),Err(e)=>json!({"accepted":false,"error":e.to_string()})}
        },_=>panic!("unknown probe operation")
    }
}
fn main(){ for line in io::stdin().lock().lines(){let v:Value=serde_json::from_str(&line.unwrap()).unwrap();println!("{}",json!({"id":v["id"],"actual":run(&v)}));} }
