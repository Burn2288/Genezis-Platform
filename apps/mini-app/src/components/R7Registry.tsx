import {useEffect,useRef,useState} from "react";
import {useI18n} from "../i18n";

export function useR7Return(detail:boolean,ready:boolean){
 const y=useRef<number|undefined>(undefined);
 useEffect(()=>{
   if(!detail&&ready&&y.current!=null){
     const id=requestAnimationFrame(()=>{window.scrollTo(0,y.current??0);y.current=undefined});
     return ()=>cancelAnimationFrame(id);
   }
 },[detail,ready]);
 return ()=>{y.current=window.scrollY};
}

export function R7Copy({code}:{code:string}){
 const ru=useI18n().locale==="ru";
 const [msg,set]=useState("");
 return <div className="r7-code"><code>{code}</code>
 <button type="button" className="r7-icon-action" aria-label={ru?"Копировать код":"Copy code"}
 onClick={async()=>{try{await navigator.clipboard.writeText(code);set(ru?"Скопировано":"Copied")}
 catch{set(ru?"Выделите код вручную":"Select the code manually")}}}>⧉</button>
 <small role="status">{msg}</small></div>;
}

export function R7Filter({values,fields,apply,people,disabled}:{
 values:string[];fields:[string,string[][]][];apply:(v:string[])=>void;
 people?:(q:string)=>Promise<string[][]>;disabled?:boolean
}){
 const ru=useI18n().locale==="ru";
 const ref=useRef<HTMLDialogElement>(null);
 const [d,set]=useState(values);
 const [q,search]=useState("");
 const [rows,show]=useState<string[][]>([]);
 const [notice,say]=useState("");
 const [visible,open]=useState(false);
 const title=ru?"Фильтры":"Filters";
 const put=(i:number,v:string)=>set(a=>a.map((x,j)=>i===j?v:x));
 useEffect(()=>{
   if(!people||!visible||!q.trim())return;
   let live=true;
   const id=setTimeout(()=>{
     say(ru?"Поиск…":"Searching…");
     people(q.trim()).then(r=>{if(live){show(r);say(r.length?"":ru?"Не найдено":"No matches")}})
     .catch(()=>{if(live)say(ru?"Поиск недоступен":"Search unavailable")});
   },350);
   return ()=>{live=false;clearTimeout(id)};
 },[q,visible]);
 return <>
  <button type="button" disabled={disabled} aria-expanded={visible} aria-haspopup="dialog"
   onClick={()=>{set(values);search("");show([]);say("");open(true);ref.current?.showModal()}}>
   {title} · {values.filter(Boolean).length}</button>
  <dialog className="r7-filter" ref={ref} aria-label={title} onClose={()=>open(false)}
    onKeyDown={e=>{if(e.key==="Enter"&&e.target instanceof HTMLInputElement)e.preventDefault()}}>
    <div className="r7-head"><strong>{title}</strong><button type="button" onClick={()=>ref.current?.close()}>{ru?"Отмена":"Cancel"}</button></div>
    {fields.map(([label,options],i)=><fieldset key={label}><legend>{label}</legend>
      {options.map(([key,text])=><button type="button" key={key} aria-pressed={d[i]===key}
       onClick={()=>put(i,d[i]===key?"":key)}>{text}{d[i]===key?" ✓":""}</button>)}
    </fieldset>)}
    {people&&<>
      <label>{ru?"Владелец проекта":"Project owner"}
        <input value={q} maxLength={128} placeholder={ru?"Имя, Telegram ID или @ник":"Name, Telegram ID or @username"}
        onChange={e=>{search(e.target.value);show([]);say("")}}/></label>
      <small role="status">{notice}</small>
      {rows.map(([id,name])=><button type="button" key={id} aria-pressed={id===d[0]}
        onClick={()=>put(0,id===d[0]?"":id)}>{name}{id===d[0]?" ✓":""}</button>)}
      <label>{ru?"Точный ID владельца":"Exact owner ID"}<input maxLength={128} value={d[0]} onChange={e=>put(0,e.target.value.trim())}/></label>
      <label>{ru?"Создан с (UTC)":"Created from (UTC)"}<input type="date" value={d[1]} max={d[2]||"9999-12-31"} onChange={e=>put(1,e.target.value)}/></label>
      <label>{ru?"По включительно (UTC)":"Through (UTC)"}<input type="date" value={d[2]} min={d[1]||"1970-01-01"} onChange={e=>put(2,e.target.value)}/></label>
    </>}
    <div className="r7-head">
      <button type="button" onClick={()=>{set(values.map(()=>""));search("");show([]);say("")}}>{ru?"Сбросить":"Reset"}</button>
      <button type="button" className="r4-primary" disabled={disabled||!!(people&&d[1]&&d[2]&&d[1]>d[2])}
       onClick={()=>{apply(d);ref.current?.close()}}>{ru?"Применить":"Apply"}</button>
    </div>
  </dialog>
 </>;
}
