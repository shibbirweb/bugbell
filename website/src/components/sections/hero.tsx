import { ArrowRight, Download } from "lucide-react";

import { GitHubMark } from "@/components/github-mark";
import { BlurFade } from "@/components/magicui/blur-fade";
import { BorderBeam } from "@/components/magicui/border-beam";
import { RingingIcon } from "@/components/ringing-icon";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import { assetPath, site } from "@/lib/site";
import { cn } from "@/lib/utils";

const exampleActions = ["Verify it's real", "Reproduce locally", "Investigate and plan", "Fix it"];

export function Hero() {
  return (
    <section id="top" className="relative overflow-hidden">
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 [background-image:radial-gradient(var(--color-border)_1px,transparent_1px)] [background-size:22px_22px] [mask-image:radial-gradient(ellipse_70%_60%_at_50%_30%,#000_40%,transparent_100%)]"
      />
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -top-40 left-1/2 h-[480px] w-[720px] -translate-x-1/2 rounded-full bg-[radial-gradient(closest-side,color-mix(in_oklch,var(--chime)_28%,transparent),transparent)]"
      />
      <div className="relative mx-auto grid max-w-6xl grid-cols-1 items-center gap-14 px-6 pt-16 pb-20 sm:pt-24 lg:grid-cols-[1.1fr_1fr] lg:pb-28">
        <div className="flex flex-col items-center text-center lg:items-start lg:text-left">
          <BlurFade delay={0.05}>
            <Badge variant="outline" className="h-6 bg-background/70 px-2.5 text-muted-foreground">
              Open source, MIT, for macOS, Windows and Linux
            </Badge>
          </BlurFade>
          <BlurFade delay={0.12} className="mt-8">
            <RingingIcon size={104} />
          </BlurFade>
          <BlurFade delay={0.2}>
            <h1 className="mt-6 text-5xl font-semibold tracking-tight sm:text-6xl">{site.name}</h1>
          </BlurFade>
          <BlurFade delay={0.28}>
            <p className="mt-4 max-w-xl text-xl text-pretty text-muted-foreground sm:text-2xl">{site.tagline}</p>
          </BlurFade>
          <BlurFade delay={0.36} className="mt-8 flex flex-wrap justify-center gap-3 lg:justify-start">
            <a href={site.latestReleaseUrl} className={cn(buttonVariants({ size: "lg" }), "h-11 gap-2 px-5 text-base")}>
              <Download className="size-4" />
              Download Bugbell
            </a>
            <a
              href={site.repositoryUrl}
              className={cn(buttonVariants({ variant: "outline", size: "lg" }), "h-11 gap-2 px-5 text-base")}
            >
              <GitHubMark className="size-4" />
              View on GitHub
            </a>
          </BlurFade>
          <BlurFade delay={0.44}>
            <p className="mt-5 text-sm text-muted-foreground">
              Reads Sentry with your own read-only token. Never changes anything there.
            </p>
          </BlurFade>
        </div>

        <div className="relative mx-auto w-full max-w-md">
          <BlurFade delay={0.5} direction="up" offset={14}>
            <div className="relative overflow-hidden rounded-2xl border bg-card/90 p-4 shadow-[0_24px_60px_-20px_rgba(31,36,48,0.25)] backdrop-blur">
              <div className="flex items-start gap-3">
                <img src={assetPath("/app-icon.svg")} alt="" width={40} height={40} className="mt-0.5" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between text-xs text-muted-foreground">
                    <span className="font-semibold text-foreground">Bugbell</span>
                    <span>now</span>
                  </div>
                  <p className="mt-1 text-sm font-medium">New Sentry issue assigned to you</p>
                  <p className="mt-0.5 truncate text-sm text-muted-foreground">
                    WEB-1A TypeError: Cannot read properties of undefined
                  </p>
                </div>
              </div>
              <BorderBeam size={90} duration={7} colorFrom="#e5484d" colorTo="#f5b83d" />
            </div>
          </BlurFade>

          <BlurFade delay={0.7} direction="up" offset={14}>
            <div className="mt-4 rounded-2xl border bg-card p-5 shadow-[0_24px_60px_-28px_rgba(31,36,48,0.25)]">
              <div className="flex items-center justify-between">
                <p className="font-mono text-xs text-muted-foreground">web-backend</p>
                <Badge variant="secondary">pending</Badge>
              </div>
              <p className="mt-2 font-medium">TypeError: Cannot read properties of undefined (reading &apos;id&apos;)</p>
              <div className="mt-4 flex flex-wrap gap-2">
                {exampleActions.map((exampleAction, actionIndex) => (
                  <span
                    key={exampleAction}
                    className={cn(
                      "rounded-full border px-3 py-1 text-xs font-medium",
                      actionIndex === 2 ? "border-bell/40 bg-accent text-accent-foreground" : "text-muted-foreground",
                    )}
                  >
                    {exampleAction}
                  </span>
                ))}
              </div>
              <div className="mt-4 rounded-lg bg-muted p-3 font-mono text-xs leading-relaxed text-muted-foreground">
                First check git status and the current branch. Then find the root cause of WEB-1A and write a plan with
                the exact change. No code edits yet.
              </div>
              <div className="mt-4 flex items-center justify-end gap-2 text-sm font-medium">
                Open in Claude Code
                <ArrowRight className="size-4 text-bell" />
              </div>
            </div>
          </BlurFade>
        </div>
      </div>
    </section>
  );
}
