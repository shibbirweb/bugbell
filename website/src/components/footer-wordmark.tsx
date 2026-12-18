"use client";

import { stagger, useAnimate, useInView, useReducedMotion } from "motion/react";
import { useEffect, useRef } from "react";

import {
  type BellGeometry,
  type BellState,
  isBellAtRest,
  pushBell,
  restingBell,
  stepBell,
} from "@/lib/bell-physics";
import { site } from "@/lib/site";
import { cn } from "@/lib/utils";

const ringSizes = ["0.22em", "0.5em", "0.78em"];

const pivotAboveWord = 0.6;

type BellSide = "left" | "right";

export function FooterWordmark() {
  const isReducedMotion = useReducedMotion() ?? false;
  const [scope, animate] = useAnimate<HTMLDivElement>();
  const isInView = useInView(scope, { amount: 0.5, once: true });
  const wordRef = useRef<HTMLDivElement>(null);
  const clapperRef = useRef<HTMLDivElement>(null);
  const leftArcsRef = useRef<HTMLDivElement>(null);
  const rightArcsRef = useRef<HTMLDivElement>(null);
  const bell = useRef<BellState>(restingBell());
  const geometry = useRef<BellGeometry | null>(null);
  const frame = useRef(0);
  const lastFrameTime = useRef<number | null>(null);
  const lastPointer = useRef<{ x: number; time: number } | null>(null);
  const isRinging = useRef(false);

  function measureGeometry() {
    const word = wordRef.current;
    const leftRing = leftArcsRef.current?.firstElementChild as HTMLElement | null;
    const rightRing = rightArcsRef.current?.firstElementChild as HTMLElement | null;
    if (!word || !leftRing || !rightRing) {
      return;
    }
    const wordHeight = word.offsetHeight;
    const strokeGap = (ring: HTMLElement) =>
      ring.offsetWidth / 2 - Number.parseFloat(getComputedStyle(ring).borderLeftWidth || "0") / 2;
    geometry.current = {
      halfWidth: word.offsetWidth / 2,
      edgeDepth: wordHeight * (pivotAboveWord + 0.5),
      leftGap: strokeGap(leftRing),
      rightGap: strokeGap(rightRing),
    };
  }

  function draw() {
    const state = bell.current;
    if (wordRef.current) {
      wordRef.current.style.transform = `rotate(${state.angle}rad)`;
    }
    if (clapperRef.current) {
      clapperRef.current.style.transform = `rotate(${state.clapperAngle - state.angle}rad)`;
    }
    if (leftArcsRef.current) {
      leftArcsRef.current.style.transform = `translateX(${-state.leftArc.offset}px)`;
    }
    if (rightArcsRef.current) {
      rightArcsRef.current.style.transform = `translateX(${state.rightArc.offset}px)`;
    }
  }

  function ringArcs(strikeSpeed: number) {
    if (isRinging.current || strikeSpeed < 0.25) {
      return;
    }
    isRinging.current = true;
    const loudness = Math.min(1, strikeSpeed / 2);
    animate(
      "[data-bell-ring]",
      { opacity: [0.7, 0.75 + 0.25 * loudness, 0.2, 0.7], scale: [1, 1 + 0.15 * loudness, 0.94, 1] },
      { duration: 0.8, delay: stagger(0.1), ease: "easeOut" },
    ).then(() => {
      isRinging.current = false;
    });
  }

  function flashArcs(side: BellSide) {
    animate(`[data-bell-ring][data-side="${side}"]`, { opacity: [1, 0.7] }, { duration: 0.5, ease: "easeOut" });
  }

  function tick(now: number) {
    const sizes = geometry.current;
    if (!sizes) {
      frame.current = 0;
      return;
    }
    const elapsed = Math.min(0.05, (now - (lastFrameTime.current ?? now)) / 1000);
    lastFrameTime.current = now;
    const substeps = Math.max(1, Math.ceil(elapsed / (1 / 240)));
    for (let substep = 0; substep < substeps; substep++) {
      const hits = stepBell(bell.current, sizes, elapsed / substeps);
      if (hits.clapperSpeed > 0) {
        ringArcs(hits.clapperSpeed);
      }
      if (hits.leftArcSpeed > 0) {
        flashArcs("left");
      }
      if (hits.rightArcSpeed > 0) {
        flashArcs("right");
      }
    }
    draw();
    if (isBellAtRest(bell.current)) {
      bell.current = restingBell();
      draw();
      frame.current = 0;
      lastFrameTime.current = null;
      return;
    }
    frame.current = requestAnimationFrame(tick);
  }

  function wake() {
    if (isReducedMotion || frame.current !== 0) {
      return;
    }
    if (!geometry.current) {
      measureGeometry();
    }
    lastFrameTime.current = null;
    frame.current = requestAnimationFrame(tick);
  }

  function handlePointerMove(event: React.PointerEvent<HTMLDivElement>) {
    if (isReducedMotion || !geometry.current || !wordRef.current) {
      return;
    }
    const previous = lastPointer.current;
    lastPointer.current = { x: event.clientX, time: event.timeStamp };
    if (!previous || event.timeStamp - previous.time > 100 || event.timeStamp === previous.time) {
      return;
    }
    const pointerVelocity = ((event.clientX - previous.x) / (event.timeStamp - previous.time)) * 1000;
    const wordBox = wordRef.current.getBoundingClientRect();
    const pivotY = wordBox.top - wordRef.current.offsetHeight * pivotAboveWord;
    const leverArm = Math.max(1, event.clientY - pivotY);
    pushBell(bell.current, pointerVelocity, leverArm, 0.06);
    wake();
  }

  useEffect(() => {
    measureGeometry();
    const word = wordRef.current;
    if (!word) {
      return;
    }
    const observer = new ResizeObserver(() => {
      measureGeometry();
    });
    observer.observe(word);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame.current);
      frame.current = 0;
    };
  }, []);

  useEffect(() => {
    if (!isInView || isReducedMotion) {
      return;
    }
    bell.current.angularVelocity = 0.35;
    wake();
  }, [isInView, isReducedMotion]);

  return (
    <div ref={scope} aria-hidden="true" className="overflow-hidden select-none">
      <div className="flex items-center justify-center pt-[0.6em] pb-[0.6em] font-[family-name:var(--font-wordmark)] text-[clamp(3.5rem,calc(min(72rem,100vw-3rem)*0.17),12.5rem)] leading-none">
        <BellRings side="left" ringsRef={leftArcsRef} />
        <div
          ref={wordRef}
          className="relative origin-[50%_-60%] px-[0.04em] will-change-transform"
          onPointerMove={handlePointerMove}
          onPointerLeave={() => {
            lastPointer.current = null;
          }}
        >
          <p className="bg-linear-to-b from-bell from-55% to-bell-deep bg-clip-text tracking-[-0.055em] text-transparent">
            {site.name.toUpperCase()}
          </p>
          <div ref={clapperRef} className="pointer-events-none absolute inset-0 origin-[50%_-60%]">
            <span className="absolute top-[0.98em] left-1/2 -ml-[0.08em] block size-[0.16em] rounded-full bg-chime" />
          </div>
        </div>
        <BellRings side="right" ringsRef={rightArcsRef} />
      </div>
    </div>
  );
}

function BellRings({ side, ringsRef }: { side: BellSide; ringsRef: React.RefObject<HTMLDivElement | null> }) {
  return (
    <div ref={ringsRef} className="relative h-[1em] w-[0.5em] shrink-0 will-change-transform">
      {ringSizes.map((ringSize) => (
        <span
          key={ringSize}
          data-bell-ring
          data-side={side}
          className={cn(
            "absolute top-1/2 block -translate-y-1/2 rounded-full border-[0.05em] border-transparent opacity-70",
            side === "left" ? "right-0 translate-x-1/2 border-l-chime" : "left-0 -translate-x-1/2 border-r-chime",
          )}
          style={{ width: ringSize, height: ringSize }}
        />
      ))}
    </div>
  );
}
