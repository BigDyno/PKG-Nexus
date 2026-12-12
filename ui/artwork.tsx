import { memo, useSyncExternalStore, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Cache,
  fallback,
  titleId,
  category,
  titleOf,
  type Art,
} from "./presentation";
import mark from "../branding/nexus.svg";

import update from "../branding/nexus-update.svg";
import dlc from "../branding/nexus-dlc.svg";
import unknown from "../branding/nexus-unknown.svg";

export const cache = new Cache();
const waiting = new Set<number>();
let running = false;
let priority: number | null = null;
let pending = false;
async function pump() {
  if (running) return;
  running = true;
  try {
    while (true) {
      const hero = priority !== null;
      const id = priority ?? waiting.keys().next().value;
      if (id === undefined || (hero && !pending)) break;
      let data: Art;
      try {
        data = await invoke<Art>("artwork", { id, hero });
      } catch (e) {
        if (e === "Busy") break;
        data = {};
      }
      cache.put(id, data);

      waiting.delete(id);
      if (hero && priority === id) {
        pending = false;
      }
    }
  } finally {
    running = false;
  }
}
const dormant = () => () => {};
export function useArtwork(id: number | null) {
  useSyncExternalStore(id === null ? dormant : cache.subscribe, cache.snapshot);
  return id === null ? undefined : cache.resolve(id);
}
export function useHero(id: number | null, display: number | null) {
  useEffect(() => {
    priority = id;
    pending = id !== null;
    void pump();
    return () => {
      priority = null;
      pending = false;
    };
  }, [id]);
  return useArtwork(display);
}
const symbols: Record<string, string> = {
  gd: "M6 6H18Q21 6 22 18Q22 22 16 16H8Q2 22 2 18Q3 6 6 6ZM6 11H10M8 9V13M16 12H16.1M18 10H18.1",
  gp: "M12 21V3M4 11L12 3L20 11",
  ac: "M3 12H21M12 3V21",
  unknown: "M3 7L12 2L21 7V17L12 22L3 17ZM3 7L12 12L21 7M12 12V22",
};
export function Badge({ art }: { art?: Art }) {
  const code = art?.category ?? "";
  return (
    <span
      className={"badge " + (Object.hasOwn(symbols, code) ? code : "unknown")}
    >
      <svg aria-hidden="true" viewBox="0 0 24 24">
        <path
          d={Object.hasOwn(symbols, code) ? symbols[code] : symbols.unknown}
        />
      </svg>
      {category(code)}
    </span>
  );
}
export function Thumb({ art }: { art?: Art }) {
  return (
    <img
      alt=""
      className={art?.icon ? "thumbnail" : "thumbnail generic"}
      src={
        art?.icon ||
        { base: mark, update, dlc, unknown }[fallback(art?.category)]
      }
    />
  );
}
export const PackageLabel = memo(function PackageLabel({
  name,
  id,
  content,
}: {
  name: string;
  id: number;
  content: string;
}) {
  const el = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  const art = useArtwork(visible ? id : null);
  useEffect(() => {
    const observer = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) {
        waiting.delete(id);
        setVisible(false);
        return;
      }
      setVisible(true);
      if (!cache.get(id)) {
        waiting.add(id);
        void pump();
      }
    });
    observer.observe(el.current!);
    return () => {
      observer.disconnect();
      waiting.delete(id);
    };
  }, [id]);
  const tags = [art?.version ? "v" + art.version : null, titleId(content)]
    .filter(Boolean)
    .join(" · ");
  return (
    <div
      ref={el}
      className="identity"
      tabIndex={0}
      title={[art?.title, name, tags, content].filter(Boolean).join("\n")}
    >
      <Thumb art={art} />
      <div className="file">
        <strong>{titleOf(name, art)}</strong>
        {art?.title && art.title !== name && <small>{name}</small>}
        <small className="tags">
          <Badge art={art} />
          {tags && " · " + tags}
        </small>
      </div>
    </div>
  );
});
