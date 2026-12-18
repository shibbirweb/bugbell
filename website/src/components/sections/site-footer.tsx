import { FooterWordmark } from "@/components/footer-wordmark";
import { GitHubMark } from "@/components/github-mark";
import { assetPath, site } from "@/lib/site";

export function SiteFooter() {
  return (
    <footer className="overflow-hidden border-t">
      <div className="mx-auto flex max-w-6xl flex-col gap-6 px-6 py-10 text-sm text-muted-foreground md:flex-row md:items-center md:justify-between">
        <div className="flex items-center gap-2">
          <img src={assetPath("/app-icon.svg")} alt="" width={24} height={24} />
          <span className="font-semibold text-foreground">{site.name}</span>
        </div>
        <nav aria-label="Footer" className="flex flex-wrap items-center gap-x-6 gap-y-2">
          <a href={site.licenseUrl} className="hover:text-foreground">
            MIT license
          </a>
          <a href={assetPath(site.diagramPath)} className="hover:text-foreground">
            Interactive diagram
          </a>
          <a href={site.slintUrl} className="hover:text-foreground">
            Made with Slint
          </a>
          <a href={site.repositoryUrl} className="inline-flex items-center gap-1.5 hover:text-foreground">
            <GitHubMark className="size-3.5" />
            GitHub
          </a>
        </nav>
      </div>
      <p className="mx-auto max-w-6xl px-6 pb-10 text-xs text-muted-foreground/80">
        Bugbell is an independent open source project, not affiliated with Sentry or Anthropic.
      </p>
      <div className="mx-auto max-w-6xl px-6 pt-6">
        <FooterWordmark />
      </div>
    </footer>
  );
}
