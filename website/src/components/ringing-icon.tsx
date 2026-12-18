"use client";

import { motion, useReducedMotion } from "motion/react";

import { assetPath } from "@/lib/site";

export function RingingIcon({ size }: { size: number }) {
  const isReducedMotion = useReducedMotion();
  const ring = {
    rotate: [0, -14, 12, -8, 5, -2, 0],
  };

  return (
    <motion.img
      src={assetPath("/app-icon.svg")}
      alt="Bugbell icon: a ladybug shaped like a bell"
      width={size}
      height={size}
      className="drop-shadow-[0_18px_30px_rgba(229,72,77,0.25)]"
      style={{ transformOrigin: "50% 12%" }}
      animate={isReducedMotion ? undefined : ring}
      whileHover={isReducedMotion ? undefined : ring}
      transition={{ duration: 1.1, delay: 0.6, ease: "easeInOut" }}
    />
  );
}
