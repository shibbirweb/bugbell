import { ActionsList } from "@/components/sections/actions-list";
import { Hero } from "@/components/sections/hero";
import { HowItWorks } from "@/components/sections/how-it-works";
import { Install } from "@/components/sections/install";
import { McpMode } from "@/components/sections/mcp-mode";
import { MenuBar } from "@/components/sections/menu-bar";
import { Privacy } from "@/components/sections/privacy";
import { SiteFooter } from "@/components/sections/site-footer";
import { SiteHeader } from "@/components/sections/site-header";

export default function HomePage() {
  return (
    <>
      <SiteHeader />
      <main>
        <Hero />
        <HowItWorks />
        <MenuBar />
        <ActionsList />
        <McpMode />
        <Privacy />
        <Install />
      </main>
      <SiteFooter />
    </>
  );
}
