"use client";

import { ArrowRight, Bell, ListChecks, SquareTerminal, UserRound } from "lucide-react";
import { motion, useInView, useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import { AnimatedBeam } from "@/components/magicui/animated-beam";
import { SectionHeading } from "@/components/section-heading";
import { assetPath, site } from "@/lib/site";
import { cn } from "@/lib/utils";

const steps = [
  {
    title: "Assigned",
    text: "Someone assigns a Sentry issue to you. Bugbell checks your assignments every few minutes with your own token.",
    icon: UserRound,
  },
  {
    title: "Notified",
    text: "A quiet notification and a count in the menu bar. Nothing pops up over your work until you click.",
    icon: Bell,
  },
  {
    title: "Pick an action",
    text: "Choose what Claude should do: verify, reproduce, plan or fix. Edit the prompt before it goes.",
    icon: ListChecks,
  },
  {
    title: "Claude starts in the right repo",
    text: "A terminal opens in the folder you mapped to that Sentry project, with Claude Code and your prompt.",
    icon: SquareTerminal,
  },
];

export function HowItWorks() {
  const containerRef = useRef<HTMLDivElement>(null);
  const sentryRef = useRef<HTMLDivElement>(null);
  const bugbellRef = useRef<HTMLDivElement>(null);
  const claudeRef = useRef<HTMLDivElement>(null);
  const stepsRef = useRef<HTMLOListElement>(null);
  const isStepsInView = useInView(stepsRef, { margin: "-80px" });
  const isReducedMotion = useReducedMotion();
  const [activeStepIndex, setActiveStepIndex] = useState(0);

  useEffect(() => {
    if (isReducedMotion || !isStepsInView) {
      return;
    }
    const timer = window.setInterval(() => {
      setActiveStepIndex((stepIndex) => (stepIndex + 1) % steps.length);
    }, 2600);
    return () => {
      window.clearInterval(timer);
    };
  }, [isReducedMotion, isStepsInView]);

  return (
    <section id="how-it-works" className="scroll-mt-16 border-t bg-card/40 py-24">
      <div className="mx-auto max-w-6xl px-6">
        <SectionHeading eyebrow="How it works" title="From assignment to a working session in four steps">
          No webhook, no Sentry integration and no admin rights. Just your token, polled from your Mac.
        </SectionHeading>

        <div ref={containerRef} className="relative mx-auto mt-14 flex max-w-3xl items-center justify-between px-2 pb-8 sm:px-10">
          <FlowNode nodeRef={sentryRef} label="Sentry">
            <span className="font-mono text-sm font-semibold text-muted-foreground">issue</span>
          </FlowNode>
          <FlowNode nodeRef={bugbellRef} label="Bugbell" isLarge>
            <img src={assetPath("/app-icon.svg")} alt="" width={56} height={56} />
          </FlowNode>
          <FlowNode nodeRef={claudeRef} label="Claude Code">
            <SquareTerminal className="size-6 text-foreground" />
          </FlowNode>
          <AnimatedBeam
            containerRef={containerRef}
            fromRef={sentryRef}
            toRef={bugbellRef}
            duration={3}
            pathColor="var(--color-border)"
            pathOpacity={1}
            gradientStartColor="#f5b83d"
            gradientStopColor="#e5484d"
          />
          <AnimatedBeam
            containerRef={containerRef}
            fromRef={bugbellRef}
            toRef={claudeRef}
            duration={3}
            delay={1.2}
            pathColor="var(--color-border)"
            pathOpacity={1}
            gradientStartColor="#e5484d"
            gradientStopColor="#1f2430"
          />
        </div>

        <ol ref={stepsRef} className="mt-16 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {steps.map((step, stepIndex) => {
            const isActive = !isReducedMotion && stepIndex === activeStepIndex;
            const StepIcon = step.icon;
            return (
              <li
                key={step.title}
                className={cn(
                  "relative rounded-2xl border bg-card p-6 transition-colors duration-500",
                  isActive ? "border-bell/40" : "",
                )}
              >
                {isActive ? (
                  <motion.span
                    layoutId="active-step"
                    aria-hidden="true"
                    className="absolute inset-x-6 top-0 h-0.5 rounded-full bg-linear-to-r from-chime to-bell"
                    transition={{ type: "spring", stiffness: 260, damping: 30 }}
                  />
                ) : null}
                <div className="flex items-center gap-3">
                  <span
                    className={cn(
                      "flex size-9 items-center justify-center rounded-full border text-sm font-semibold transition-colors duration-500",
                      isActive ? "border-bell bg-bell text-white" : "bg-muted text-muted-foreground",
                    )}
                  >
                    {stepIndex + 1}
                  </span>
                  <StepIcon className="size-5 text-muted-foreground" />
                </div>
                <h3 className="mt-5 font-semibold">{step.title}</h3>
                <p className="mt-2 text-sm leading-relaxed text-muted-foreground">{step.text}</p>
              </li>
            );
          })}
        </ol>

        <p className="mt-10 text-center">
          <a
            href={assetPath(site.diagramPath)}
            className="inline-flex items-center gap-1.5 font-medium text-bell-deep underline-offset-4 hover:underline"
          >
            Open the interactive diagram
            <ArrowRight className="size-4" />
          </a>
        </p>
      </div>
    </section>
  );
}

function FlowNode({
  nodeRef,
  label,
  isLarge = false,
  children,
}: {
  nodeRef: React.RefObject<HTMLDivElement | null>;
  label: string;
  isLarge?: boolean;
  children: React.ReactNode;
}) {
  return (
    <div
      ref={nodeRef}
      className={cn(
        "relative z-10 flex items-center justify-center rounded-2xl border bg-card shadow-sm",
        isLarge ? "size-20" : "size-14",
      )}
    >
      {children}
      <span className="absolute top-full left-1/2 mt-3 -translate-x-1/2 text-sm font-medium whitespace-nowrap">
        {label}
      </span>
    </div>
  );
}
