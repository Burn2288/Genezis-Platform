import { useEffect, useMemo, useRef, useState } from "react";
import { callContract, isApiError, newRequestId } from "../api/client";

export const intervals = [5, 10, 15, 20, 30, 60];
type Command = {action:"status" | "activity"} | {action:"set"; minutes:number};
type Status = {session_id:string; minutes:number; max_minutes:number; remaining_ms:number};

export function useIdle(id:string | null, version:number, expire:()=>void) {
  const [policy, setPolicy] = useState<Status>();
  const [error, fail] = useState(false);
  const [saving, busy] = useState(false);
  const until = useRef(0);
  const send = useRef<(command:Command)=>void>(()=>{});

  useEffect(() => {
    until.current = 0;
    busy(false);
    fail(false);
    if (!id) { setPolicy(undefined); return; }
    const controller = new AbortController();
    const {signal} = controller;
    let timer = 0;
    let deadline = 0;
    let last = 0;
    let seq = 0;
    let writing = false;

    const check = () => {
      if (deadline && Date.now() >= deadline) {
        void request({action:"status"});
      }
    };

    async function request(command:Command) {
      if (signal.aborted || writing) return;
      const save = command.action === "set";
      if (save) { writing = true; busy(true); }
      const n = ++seq;
      const start = Date.now();
      try {
        const {result:r} = await callContract<Status>("FT.session.idle.v1", {
          request_id:newRequestId("idle"), scope:{kind:"GLOBAL_OWNER"},
          input:{session_id:id, idle:command}, expected_version:version,
          idempotency_key:newRequestId("idle-key"),
        }, {mutation:true, signal});
        if (signal.aborted || n !== seq) return;
        if (r.session_id !== id || !intervals.includes(r.minutes) ||
            !intervals.includes(r.max_minutes) || r.minutes > r.max_minutes ||
            !Number.isSafeInteger(r.remaining_ms) || r.remaining_ms <= 0 ||
            r.remaining_ms > r.minutes * 60000) throw Error();
        setPolicy(old => old?.session_id === id && old.minutes === r.minutes &&
          old.max_minutes === r.max_minutes ? old : r);
        fail(false);
        deadline = start + r.remaining_ms;
        until.current = deadline;
        window.clearTimeout(timer);
        timer = window.setTimeout(check, Math.max(100, deadline - Date.now() + 50));
      } catch (e) {
        if (signal.aborted || n !== seq) return;
        if ((isApiError(e) && (e.httpStatus === 401 || e.code === "SESSION_EXPIRED")) ||
            (deadline && Date.now() >= deadline)) expire();
        else {
          fail(true);
          if (!deadline) timer = window.setTimeout(() => void request({action:"status"}), 15000);
        }
      } finally {
        if (save && !signal.aborted) { writing = false; busy(false); }
      }
    }

    const activity = (event:Event) => {
      if (!event.isTrusted || document.visibilityState !== "visible") return;
      const now = Date.now();
      if (deadline && now >= deadline) { check(); return; }
      if (now - last < 10000) return;
      last = now;
      void request({action:"activity"});
    };
    const resume = () => {
      if (document.visibilityState === "visible") void request({action:"status"});
    };
    send.current = request;
    void request({action:"status"});
    for (const type of ["pointerdown","keydown","input","wheel","touchmove"]) {
      document.addEventListener(type, activity, {capture:true, passive:true, signal});
    }
    document.addEventListener("visibilitychange", resume, {signal});
    window.addEventListener("pageshow", resume, {signal});
    return () => {
      controller.abort();
      window.clearTimeout(timer);
      send.current = () => {};
    };
  }, [id, version, expire]);

  return useMemo(() => ({until, policy:policy?.session_id === id ? policy : undefined, error, saving,
    save:(minutes:number)=>send.current({action:"set", minutes}),
    retry:()=>send.current({action:"status"})}), [policy, id, error, saving]);
}
