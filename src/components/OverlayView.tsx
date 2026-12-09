import React, { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AnimationType, CONCRETE_ANIMATIONS, ConcreteAnimationType } from "../types";

interface OverlayBurst {
  uid: string;
  text: string;
  animation: ConcreteAnimationType;
  seed: number;
}

const BURST_DURATION_MS = 2800;

function resolveAnimation(requested?: AnimationType): ConcreteAnimationType | null {
  if (requested === "none") return null;
  if (!requested || requested === "random") {
    const idx = Math.floor(Math.random() * CONCRETE_ANIMATIONS.length);
    return CONCRETE_ANIMATIONS[idx].value;
  }
  return requested;
}

function buildRingChars(text: string): string[] {
  const clean = text.trim();
  if (!clean) return [];
  const segment = `${clean} • `;
  let repeated = segment;
  while (repeated.length < 22) {
    repeated += segment;
  }
  return Array.from(repeated);
}

function scatterOffset(index: number, total: number, seed: number) {
  const angle = ((index + 0.5) / Math.max(total, 1)) * Math.PI * 2 + seed * 1.7;
  const distX = 18 + ((index * 37 + Math.round(seed * 100)) % 24);
  const distY = 14 + ((index * 53 + Math.round(seed * 100)) % 22);
  const rot = (((index * 29 + Math.round(seed * 100)) % 50) - 25);
  return {
    tx: `${Math.cos(angle) * distX}vw`,
    ty: `${Math.sin(angle) * distY}vh`,
    rot: `${rot}deg`,
  };
}

export const OverlayView: React.FC = () => {
  const [bursts, setBursts] = useState<OverlayBurst[]>([]);
  const timersRef = useRef<Map<string, number>>(new Map());

  useEffect(() => {
    const unlisteners: Array<() => void> = [];

    listen<{ id: string; text: string; animationType?: AnimationType }>(
      "overlay-play",
      (event) => {
        const text = (event.payload.text || "").trim();
        if (!text) return;

        const animation = resolveAnimation(event.payload.animationType);
        if (!animation) return;

        const uid = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
        const seed = Math.random();
        setBursts((prev) => [...prev.slice(-2), { uid, text, animation, seed }]);

        const timer = window.setTimeout(() => {
          setBursts((prev) => prev.filter((b) => b.uid !== uid));
          timersRef.current.delete(uid);
        }, BURST_DURATION_MS);

        timersRef.current.set(uid, timer);
      }
    ).then((u) => unlisteners.push(u));

    listen("overlay-clear", () => {
      timersRef.current.forEach((t) => window.clearTimeout(t));
      timersRef.current.clear();
      setBursts([]);
    }).then((u) => unlisteners.push(u));

    return () => {
      unlisteners.forEach((u) => u());
      timersRef.current.forEach((t) => window.clearTimeout(t));
      timersRef.current.clear();
    };
  }, []);

  if (bursts.length === 0) {
    return null;
  }

  return (
    <div className="overlay-fullscreen-stage">
      {bursts.map((burst) => {
        const isRing =
          burst.animation === "orbit_circle" ||
          burst.animation === "vortex_spiral" ||
          burst.animation === "orbit_double";

        const chars = isRing ? buildRingChars(burst.text) : Array.from(burst.text);
        const total = chars.length;

        if (isRing) {
          return (
            <div key={burst.uid} className={`anim-scene anim-${burst.animation}`}>
              <div className="ring-core-emblem">
                <img src="/app-icon.png" alt="" />
              </div>
              <div className="ring-orbit">
                {chars.map((ch, idx) => {
                  const angleDeg = (idx / Math.max(total, 1)) * 360;
                  return (
                    <span
                      key={idx}
                      className="ring-char"
                      style={
                        {
                          "--i": idx,
                          "--total": total,
                          "--angle": `${angleDeg}deg`,
                        } as React.CSSProperties
                      }
                    >
                      <span className="ring-char-inner">{ch === " " ? "\u00A0" : ch}</span>
                    </span>
                  );
                })}
              </div>
            </div>
          );
        }

        return (
          <div key={burst.uid} className={`anim-scene anim-${burst.animation}`}>
            <div className="linear-emblem">
              <img src="/app-icon.png" alt="" />
            </div>
            <div className="linear-text-wrap">
              {chars.map((ch, idx) => {
                const sc =
                  burst.animation === "scatter_boom"
                    ? scatterOffset(idx, total, burst.seed)
                    : null;
                return (
                  <span
                    key={idx}
                    className="kinetic-char"
                    data-char={ch === " " ? "\u00A0" : ch}
                    style={
                      {
                        "--i": idx,
                        "--total": total,
                        ...(sc
                          ? { "--tx": sc.tx, "--ty": sc.ty, "--rot": sc.rot }
                          : {}),
                      } as React.CSSProperties
                    }
                  >
                    {ch === " " ? "\u00A0" : ch}
                  </span>
                );
              })}
            </div>
          </div>
        );
      })}
    </div>
  );
};
