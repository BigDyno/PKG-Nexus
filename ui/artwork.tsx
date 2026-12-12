import { memo, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cache, category, titleOf, type Art } from "./presentation";
import mark from "../branding/nexus.svg";

const cache = new Cache();
const waiting = new Map<number, (a: Art) => void>();
let running = false;
let priority: number | null = null;
let banner: ((a: Art) => void) | null = null;
async function pump() {
  if (running) return;
  running = true;
  try {
    while (true) {
      const hero = priority !== null;
      const id = priority ?? waiting.keys().next().value;
      if (id === undefined || (hero && !banner)) break;
      let data: Art;
      try {
        data = await invoke<Art>("artwork", { id, hero });
      } catch (e) {
        if (e === "Busy") break;
        data = {};
      }
      cache.put(id, data);
      waiting.get(id)?.(cache.get(id)!);
      waiting.delete(id);
      if (hero && priority === id) {
        banner?.(data);
        banner = null;
      }
    }
  } finally {
    running = false;
  }
}
export function useHero(id: number | null) {
  const [art, set] = useState<{ id: number; data: Art }>();
  useEffect(() => {
    priority = id;
    banner = id === null ? null : (data) => set({ id, data });
    void pump();
    return () => {
      priority = null;
      banner = null;
    };
  }, [id]);
  return id === null ? undefined : art?.id === id ? art.data : cache.get(id);
}

export function Thumb({ art }: { art?: Art }) {
  return (
    <img
      alt=""
      className={art?.icon ? "thumbnail" : "thumbnail generic"}
      src={art?.icon || mark}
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
  const [art, set] = useState<Art>();
  useEffect(() => {
    const observer = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) {
        waiting.delete(id);
        set(undefined);
        return;
      }
      const cached = cache.get(id);
      if (cached) set(cached);
      else {
        waiting.set(id, set);
        void pump();
      }
    });
    observer.observe(el.current!);
    return () => {
      observer.disconnect();
      waiting.delete(id);
    };
  }, [id]);
  const tid = content.slice(7, 16);
  const tags = [
    /^[A-Z]{4}[0-9]{5}$/.test(tid) ? tid : null,
    category(art?.category),
    art?.version ? "v" + art.version : null,
  ]
    .filter(Boolean)
    .join("  ·  ");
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
        <small className="tags">{tags}</small>
      </div>
    </div>
  );
});
