"use client";

import { motion, useReducedMotion } from "motion/react";

import { assetPath, site } from "@/lib/site";

const counterLetter = "g";

const wordVariants = {
  hidden: {},
  shown: {
    transition: {
      staggerChildren: 0.08,
    },
  },
};

const letterVariants = {
  hidden: {
    y: "60%",
    opacity: 0,
  },
  shown: {
    y: "0%",
    opacity: 1,
  },
};

export function FooterWordmark() {
  const isReducedMotion = useReducedMotion();
  const letters = site.name.split("");

  return (
    <div
      aria-hidden="true"
      className="pointer-events-none overflow-hidden select-none [mask-image:linear-gradient(to_bottom,#000_85%,transparent)]"
    >
      <motion.p
        className="-mb-[0.15em] flex justify-center font-[family-name:var(--font-wordmark)] text-[clamp(5rem,calc(min(72rem,100vw-3rem)*0.265),19rem)] leading-none font-extrabold tracking-[-0.06em] whitespace-nowrap"
        initial={isReducedMotion ? false : "hidden"}
        whileInView="shown"
        viewport={{ once: true, amount: 0.4 }}
        variants={wordVariants}
      >
        {letters.map((letter, letterIndex) => (
          <motion.span
            key={`${letter}-${letterIndex}`}
            data-reveal
            className="relative inline-block bg-linear-to-b from-bell via-bell to-chime bg-clip-text pr-[0.03em] text-transparent"
            variants={letterVariants}
            transition={{ duration: 0.6, ease: [0.22, 1, 0.36, 1] }}
          >
            {letter}
            {letter === counterLetter ? (
              <img
                src={assetPath("/app-icon.svg")}
                alt=""
                className="absolute top-[0.457em] left-[0.29em] size-[0.236em] -translate-x-1/2"
              />
            ) : null}
          </motion.span>
        ))}
      </motion.p>
    </div>
  );
}
