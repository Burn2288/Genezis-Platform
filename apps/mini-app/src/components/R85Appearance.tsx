import { createContext } from "react";
import { R3Icon } from "./R3";
import type { useSpacePreferences } from "./R3Space";

export const AppearanceContext = createContext<ReturnType<typeof useSpacePreferences> | null>(null);
export function Appearance({ru, prefs}: {ru:boolean; prefs:ReturnType<typeof useSpacePreferences>}) {
  const {view,update} = prefs;
  return <>
      <div className="r3-cap r7-caption">
        {ru ? "Вид интерфейса" : "Interface layout"}
        <small role="status">{prefs.notice?.field === "lite" &&
          (ru ? "Сохранено" : "Saved")}</small>
      </div>
      <div className="r3-segment" role="group" aria-label={ru ? "Вид интерфейса" : "Interface layout"}>
        {(ru ? ["Компактный", "Информативный"] : ["Compact", "Informative"]).map((mode, i) => <button type="button" key={mode}
          className="r85-choice" aria-pressed={view.lite === (i === 0)}
          onClick={() => update({ ...view, lite: i === 0 })}><R3Icon name={i ? "hybrid" : "grid"} size={16} />{mode}</button>)}
      </div>
      <small className="r6-meta">{view.lite
        ? (ru ? "Плитки с названиями разделов" : "Tiles with section names")
        : (ru ? "Названия и короткие пояснения" : "Names and short descriptions")}</small>
  </>;
}
