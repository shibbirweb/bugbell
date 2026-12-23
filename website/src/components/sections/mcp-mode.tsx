import { CopyButton } from "@/components/copy-button";
import { BlurFade } from "@/components/magicui/blur-fade";
import { BorderBeam } from "@/components/magicui/border-beam";
import { SectionHeading } from "@/components/section-heading";

const addCommand = "claude mcp add --scope user bugbell -- /Applications/Bugbell.app/Contents/MacOS/bugbell mcp";

const tools = [
  {
    name: "list_issues",
    text: "issues waiting for you",
  },
  {
    name: "get_issue",
    text: "one issue with its details",
  },
  {
    name: "check_now",
    text: "poll Sentry right away",
  },
  {
    name: "list_templates",
    text: "the prompt templates, yours included",
  },
  {
    name: "get_prompt",
    text: "the prompt for a template",
  },
  {
    name: "set_status",
    text: "mark handled, snoozed or ignored",
  },
];

export function McpMode() {
  return (
    <section id="mcp" className="scroll-mt-16 py-24">
      <div className="mx-auto grid max-w-6xl grid-cols-1 items-center gap-12 px-6 lg:grid-cols-2">
        <SectionHeading
          eyebrow="MCP mode"
          title="Ask Claude what's new, from any session"
          className="lg:mx-0 lg:text-left"
        >
          The same app, run as <code className="font-mono text-base">bugbell mcp</code>, is a local MCP server over
          Bugbell&apos;s own state. A Claude Code skill ships with it, so a session can pick up your next issue.
        </SectionHeading>

        <BlurFade inView>
          <div className="relative overflow-hidden rounded-2xl bg-ink text-white shadow-[0_30px_70px_-30px_rgba(31,36,48,0.6)]">
            <div className="flex items-center justify-between border-b border-white/10 px-4 py-2">
              <span className="font-mono text-xs text-white/50">Add to Claude Code</span>
              <CopyButton text={addCommand} />
            </div>
            <pre className="overflow-x-auto px-4 py-4 font-mono text-[13px] leading-relaxed">
              <code>
                <span className="text-chime">claude</span> mcp add --scope user bugbell -- \{"\n"}
                {"  "}/Applications/Bugbell.app/Contents/MacOS/bugbell mcp
              </code>
            </pre>
            <ul className="grid gap-1 border-t border-white/10 px-4 py-4 font-mono text-[13px]">
              {tools.map((tool) => (
                <li key={tool.name} className="flex gap-3">
                  <span className="text-[#ff8a8e]">{tool.name}</span>
                  <span className="text-white/45">{tool.text}</span>
                </li>
              ))}
            </ul>
            <BorderBeam size={120} duration={9} colorFrom="#f5b83d" colorTo="#e5484d" />
          </div>
          <p className="mt-4 text-sm text-muted-foreground">
            MCP mode never opens a terminal, never edits Sentry and never returns your token.
          </p>
        </BlurFade>
      </div>
    </section>
  );
}
