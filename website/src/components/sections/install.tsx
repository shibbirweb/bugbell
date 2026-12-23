import { Download } from "lucide-react";

import { BlurFade } from "@/components/magicui/blur-fade";
import { SectionHeading } from "@/components/section-heading";
import { buttonVariants } from "@/components/ui/button";
import { site } from "@/lib/site";
import { cn } from "@/lib/utils";

const installSteps = [
  {
    title: "Download",
    text: "Get the file for your Mac, Windows or Linux computer from the latest GitHub release.",
  },
  {
    title: "Open it once",
    text: "On a Mac, move Bugbell.app to Applications. It is signed ad hoc, not notarized, so macOS blocks the first open: click Done, then Open Anyway in System Settings, Privacy & Security. On Windows, click More info, then Run anyway. On Linux, follow INSTALL.txt.",
  },
  {
    title: "Add your token",
    text: "Create a Sentry personal token with read scopes and paste it in Settings. It goes straight to the keychain.",
  },
  {
    title: "Map your projects",
    text: "One line per Sentry project and the folder of its repo, then Bugbell starts watching.",
  },
];

export function Install() {
  return (
    <section id="install" className="scroll-mt-16 py-24">
      <div className="mx-auto max-w-6xl px-6">
        <SectionHeading eyebrow="Install" title="Up and running in a few minutes">
          For macOS, and as a preview for Windows and Linux.
        </SectionHeading>

        <div className="mx-auto mt-12 grid max-w-5xl grid-cols-1 gap-10 lg:grid-cols-[1.2fr_1fr]">
          <ol className="grid gap-6">
            {installSteps.map((installStep, stepIndex) => (
              <li key={installStep.title}>
                <BlurFade inView delay={0.05 * stepIndex} className="flex gap-4">
                  <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-ink text-sm font-semibold text-primary-foreground">
                    {stepIndex + 1}
                  </span>
                  <div>
                    <h3 className="font-semibold">{installStep.title}</h3>
                    <p className="mt-1 text-sm leading-relaxed text-muted-foreground">{installStep.text}</p>
                  </div>
                </BlurFade>
              </li>
            ))}
          </ol>

          <BlurFade inView delay={0.15} className="flex flex-col gap-4">
            <div className="rounded-2xl border bg-card p-5">
              <p className="text-sm font-medium">Project mapping in Settings</p>
              <pre className="mt-3 overflow-x-auto rounded-lg bg-muted p-3 font-mono text-[13px] leading-relaxed">
                <code>
                  web-backend = /path/to/repo{"\n"}
                  web-frontend = /path/to/other-repo
                </code>
              </pre>
            </div>
            <div className="rounded-2xl border bg-card p-5">
              <p className="text-sm font-medium">Build from source</p>
              <pre className="mt-3 overflow-x-auto rounded-lg bg-muted p-3 font-mono text-[13px]">
                <code>cargo build --release</code>
              </pre>
            </div>
            <a href={site.latestReleaseUrl} className={cn(buttonVariants({ size: "lg" }), "h-11 gap-2 text-base")}>
              <Download className="size-4" />
              Download the latest release
            </a>
          </BlurFade>
        </div>
      </div>
    </section>
  );
}
