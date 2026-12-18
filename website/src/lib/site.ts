export const site = {
  name: "Bugbell",
  tagline: "Rings when a Sentry issue lands on you, then hands it to Claude Code.",
  repositoryUrl: "https://github.com/shibbirweb/bugbell",
  latestReleaseUrl: "https://github.com/shibbirweb/bugbell/releases/latest",
  licenseUrl: "https://github.com/shibbirweb/bugbell/blob/main/LICENSE.md",
  slintUrl: "https://slint.dev",
  diagramPath: "/diagram/",
};

export function assetPath(path: string): string {
  return `${process.env.NEXT_PUBLIC_BASE_PATH ?? ""}${path}`;
}
