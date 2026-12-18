"use client";

import { stagger, useAnimate, useInView, useReducedMotion } from "motion/react";
import { useEffect, useRef } from "react";

import { site } from "@/lib/site";
import { cn } from "@/lib/utils";

const ringSizes = ["0.42em", "0.7em", "0.98em"];

export function FooterWordmark() {
  const isReducedMotion = useReducedMotion() ?? false;
  const [scope, animate] = useAnimate<HTMLDivElement>();
  const isInView = useInView(scope, { amount: 0.5, once: true });
  const isRinging = useRef(false);

  function strikeBell() {
    if (isReducedMotion || isRinging.current) {
      return;
    }
    isRinging.current = true;
    animate(
      "[data-bell-word]",
      { rotate: [0, -4, 3.2, -2.3, 1.5, -0.8, 0.35, 0] },
      { duration: 1.8, ease: "easeOut" },
    );
    animate(
      "[data-bell-clapper]",
      { x: ["0em", "0.09em", "-0.08em", "0.06em", "-0.04em", "0.02em", "0em"] },
      { duration: 1.8, ease: "easeOut" },
    );
    animate(
      "[data-bell-ring]",
      { opacity: [0.7, 1, 0.2, 0.7], scale: [1, 1.12, 0.92, 1] },
      { duration: 0.9, delay: stagger(0.12), repeat: 2, ease: "easeOut" },
    ).then(() => {
      isRinging.current = false;
    });
  }

  useEffect(() => {
    if (isInView) {
      strikeBell();
    }
  }, [isInView]);

  return (
    <div ref={scope} aria-hidden="true" className="overflow-hidden pt-6 pb-10 select-none" onMouseEnter={strikeBell}>
      <div className="flex items-center justify-center font-[family-name:var(--font-wordmark)] text-[clamp(3.5rem,calc(min(72rem,100vw-3rem)*0.17),12.5rem)] leading-none">
        <BellRings side="left" />
        <div data-bell-word className="relative origin-[50%_-60%] px-[0.04em]">
          <p className="bg-linear-to-b from-bell from-55% to-bell-deep bg-clip-text tracking-[-0.055em] text-transparent">
            {site.name.toUpperCase()}
          </p>
          <span
            data-bell-clapper
            className="absolute top-[0.98em] left-1/2 -ml-[0.08em] block size-[0.16em] rounded-full bg-chime"
          />
        </div>
        <BellRings side="right" />
      </div>
    </div>
  );
}

function BellRings({ side }: { side: "left" | "right" }) {
  return (
    <div className="relative h-[1em] w-[0.5em] shrink-0">
      {ringSizes.map((ringSize) => (
        <span
          key={ringSize}
          data-bell-ring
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
