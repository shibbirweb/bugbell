import { GitHubMark } from "@/components/github-mark";
import { MobileNav } from "@/components/mobile-nav";
import { buttonVariants } from "@/components/ui/button";
import { assetPath, site } from "@/lib/site";
import { cn } from "@/lib/utils";

const navigationLinks = [
  {
    href: "#how-it-works",
    label: "How it works",
  },
  {
    href: "#architecture",
    label: "Diagram",
  },
  {
    href: "#actions",
    label: "Actions",
  },
  {
    href: "#mcp",
    label: "MCP",
  },
  {
    href: "#privacy",
    label: "Privacy",
  },
  {
    href: "#install",
    label: "Install",
  },
];

export function SiteHeader() {
  return (
    <header className="sticky top-0 z-40 border-b border-border/70 bg-background/80 backdrop-blur-md">
      <div className="relative mx-auto flex h-14 max-w-6xl items-center justify-between gap-6 px-6">
        <a href="#top" className="flex items-center gap-2 font-semibold tracking-tight">
          <img src={assetPath("/app-icon.svg")} alt="" width={28} height={28} />
          {site.name}
        </a>
        <nav aria-label="Sections" className="hidden items-center gap-6 text-sm text-muted-foreground md:flex">
          {navigationLinks.map((navigationLink) => (
            <a key={navigationLink.href} href={navigationLink.href} className="transition-colors hover:text-foreground">
              {navigationLink.label}
            </a>
          ))}
        </nav>
        <div className="flex items-center gap-2">
          <a href={site.repositoryUrl} className={cn(buttonVariants({ variant: "outline", size: "sm" }), "gap-1.5")}>
            <GitHubMark className="size-3.5" />
            GitHub
          </a>
          <MobileNav links={navigationLinks} />
        </div>
      </div>
    </header>
  );
}
