import { BatteryFull, Search, Wifi } from "lucide-react";

import { BlurFade } from "@/components/magicui/blur-fade";
import { SectionHeading } from "@/components/section-heading";
import { assetPath } from "@/lib/site";
import { cn } from "@/lib/utils";

const menuItems = [
  "2 issues waiting",
  "WEB-1A TypeError: Cannot read properties...",
  "API-7C Timeout calling the payments service",
  "Check now",
  "Pause",
  "Settings...",
  "Quit Bugbell",
];

export function MenuBar() {
  return (
    <section className="py-24">
      <div className="mx-auto max-w-6xl px-6">
        <SectionHeading eyebrow="In your menu bar" title="A small bell that only rings for you">
          A one-colour template icon, so it fits light and dark menu bars. A count shows how many issues wait for you.
        </SectionHeading>

        <div className="mx-auto mt-14 grid max-w-4xl grid-cols-1 gap-6 md:grid-cols-2">
          <BlurFade inView>
            <MenuBarPreview isDark={false} />
            <div className="mx-auto mt-3 w-64 rounded-xl border bg-card/95 p-1.5 text-sm shadow-lg">
              {menuItems.map((menuItem, itemIndex) => (
                <div
                  key={menuItem}
                  className={cn(
                    "truncate rounded-md px-2.5 py-1.5",
                    itemIndex === 0 ? "text-xs font-semibold text-muted-foreground" : "",
                    itemIndex === 1 ? "bg-accent text-accent-foreground" : "",
                    itemIndex === 3 || itemIndex === 6 ? "mt-1 border-t pt-2" : "",
                  )}
                >
                  {menuItem}
                </div>
              ))}
            </div>
          </BlurFade>
          <BlurFade inView delay={0.1}>
            <MenuBarPreview isDark />
            <p className="mt-6 text-center text-sm text-muted-foreground md:text-left">
              The same icon on a dark menu bar. A preview drawn for this page: screenshots come with the first release.
            </p>
          </BlurFade>
        </div>
      </div>
    </section>
  );
}

function MenuBarPreview({ isDark }: { isDark: boolean }) {
  return (
    <div
      className={cn(
        "flex h-9 items-center justify-end gap-4 rounded-xl border px-4 text-[13px] font-medium",
        isDark ? "border-white/10 bg-[#24262d] text-white/90" : "bg-white/90 text-ink",
      )}
      role="img"
      aria-label={isDark ? "Bugbell icon with a count of 2 on a dark menu bar" : "Bugbell icon with a count of 2 on a light menu bar"}
    >
      <span className="flex items-center gap-1">
        <img
          src={assetPath("/tray-template.svg")}
          alt=""
          width={18}
          height={18}
          className={cn(isDark ? "invert" : "")}
        />
        <span className="tabular-nums">2</span>
      </span>
      <Wifi className="size-4 opacity-80" />
      <BatteryFull className="size-4 opacity-80" />
      <Search className="size-3.5 opacity-80" />
      <span className="tabular-nums opacity-90">Wed 10:24</span>
    </div>
  );
}
