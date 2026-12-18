import { Clock, EyeOff, FlaskConical, GitBranch, Map as MapIcon, ShieldCheck, SquareTerminal, Wrench } from "lucide-react";

import { BlurFade } from "@/components/magicui/blur-fade";
import { Marquee } from "@/components/magicui/marquee";
import { SectionHeading } from "@/components/section-heading";

const actions = [
  {
    name: "Verify it's real",
    text: "Real bug, noise, a bot, or already fixed? Claude checks trends, releases and whether the code path still exists, and ends with a short verdict.",
    icon: ShieldCheck,
  },
  {
    name: "Reproduce locally",
    text: "Claude finds the steps and data that trigger it, reproduces it in your local environment and reports the evidence. No fix yet.",
    icon: FlaskConical,
  },
  {
    name: "Investigate and plan",
    text: "Claude finds the root cause in the code and writes a plan with the exact change. No code edits.",
    icon: MapIcon,
  },
  {
    name: "Fix it",
    text: "Claude makes the smallest fix on a new branch, verifies it, and stops before committing so you review it.",
    icon: Wrench,
  },
  {
    name: "Just open a session",
    text: "Claude loads the issue, sums it up in a few lines, then waits for you.",
    icon: SquareTerminal,
  },
  {
    name: "Later",
    text: "Snooze it. It comes back after the snooze time you set.",
    icon: Clock,
  },
  {
    name: "Ignore",
    text: "Stop reminding you about it. Nothing changes in Sentry.",
    icon: EyeOff,
  },
];

export function ActionsList() {
  return (
    <section id="actions" className="scroll-mt-16 border-t bg-card/40 py-24">
      <div className="mx-auto max-w-6xl px-6">
        <SectionHeading eyebrow="Actions" title="You decide what Claude does with each issue">
          Pick an action when it suits you, read the prompt, change anything, then send it.
        </SectionHeading>
      </div>

      <div className="relative mt-12">
        <Marquee pauseOnHover className="[--duration:36s] [--gap:0.75rem]">
          {actions.map((action) => (
            <span
              key={action.name}
              className="flex items-center gap-2 rounded-full border bg-card px-4 py-2 text-sm font-medium whitespace-nowrap shadow-xs"
            >
              <action.icon className="size-4 text-bell" />
              {action.name}
            </span>
          ))}
        </Marquee>
        <div className="pointer-events-none absolute inset-y-0 left-0 w-1/6 bg-linear-to-r from-background" />
        <div className="pointer-events-none absolute inset-y-0 right-0 w-1/6 bg-linear-to-l from-background" />
      </div>

      <div className="mx-auto mt-12 grid max-w-6xl gap-4 px-6 sm:grid-cols-2 lg:grid-cols-4">
        {actions.map((action, actionIndex) => (
          <BlurFade key={action.name} inView delay={0.04 * actionIndex} className="h-full">
            <div className="h-full rounded-2xl border bg-card p-6">
              <action.icon className="size-5 text-bell" />
              <h3 className="mt-4 font-semibold">{action.name}</h3>
              <p className="mt-2 text-sm leading-relaxed text-muted-foreground">{action.text}</p>
            </div>
          </BlurFade>
        ))}
        <BlurFade inView delay={0.3} className="h-full">
          <div className="h-full rounded-2xl border border-ink bg-ink p-6 text-primary-foreground">
            <GitBranch className="size-5 text-chime" />
            <h3 className="mt-4 font-semibold">Every prompt starts with a safety check</h3>
            <p className="mt-2 text-sm leading-relaxed text-white/70">
              Claude looks at git status and the current branch first, and stops to ask before switching branches or
              editing when work is in progress.
            </p>
          </div>
        </BlurFade>
      </div>
    </section>
  );
}
