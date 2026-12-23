import { HardDrive, KeyRound, Lock } from "lucide-react";

import { BlurFade } from "@/components/magicui/blur-fade";
import { SectionHeading } from "@/components/section-heading";

const promises = [
  {
    title: "Read-only",
    text: "Bugbell only sends GET requests to Sentry. It never resolves, assigns or edits an issue. A personal token with read scopes (Issue and Event, Project, Organization) is all it needs.",
    icon: Lock,
  },
  {
    title: "Token in the keychain only",
    text: "Your token lives in the system keychain. It is never written to a file, logged, or handed to Claude through MCP.",
    icon: KeyRound,
  },
  {
    title: "Stays on your Mac",
    text: "No server, no account and no analytics. Settings, state and prompt files sit in the app data folder on your machine. What the Details tab shows is only held in memory.",
    icon: HardDrive,
  },
];

export function Privacy() {
  return (
    <section id="privacy" className="scroll-mt-16 border-t bg-card/40 py-24">
      <div className="mx-auto max-w-6xl px-6">
        <SectionHeading eyebrow="Privacy" title="Your token, your machine, nothing written back" />
        <div className="mt-12 grid gap-4 md:grid-cols-3">
          {promises.map((promise, promiseIndex) => (
            <BlurFade key={promise.title} inView delay={0.06 * promiseIndex} className="h-full">
              <div className="h-full rounded-2xl border bg-card p-6">
                <span className="flex size-10 items-center justify-center rounded-xl bg-accent">
                  <promise.icon className="size-5 text-bell" />
                </span>
                <h3 className="mt-5 font-semibold">{promise.title}</h3>
                <p className="mt-2 text-sm leading-relaxed text-muted-foreground">{promise.text}</p>
              </div>
            </BlurFade>
          ))}
        </div>
      </div>
    </section>
  );
}
