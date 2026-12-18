"use client";

import { Menu, X } from "lucide-react";
import { useEffect, useRef } from "react";

export function MobileNav({ links }: { links: { href: string; label: string }[] }) {
  const menuRef = useRef<HTMLDetailsElement>(null);

  function closeMenu() {
    if (menuRef.current) {
      menuRef.current.open = false;
    }
  }

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        closeMenu();
      }
    }
    function handlePointerDown(event: PointerEvent) {
      if (menuRef.current?.open && !menuRef.current.contains(event.target as Node)) {
        closeMenu();
      }
    }
    document.addEventListener("keydown", handleKeyDown);
    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, []);

  return (
    <details ref={menuRef} className="group md:hidden">
      <summary
        aria-label="Menu"
        className="flex size-8 cursor-pointer list-none items-center justify-center rounded-lg border bg-background text-foreground transition-colors hover:bg-muted [&::-webkit-details-marker]:hidden"
      >
        <Menu className="size-4 group-open:hidden" />
        <X className="hidden size-4 group-open:block" />
      </summary>
      <nav
        aria-label="Sections"
        className="absolute inset-x-0 top-full border-b bg-background px-6 pt-2 pb-4 shadow-[0_16px_32px_-24px_rgba(31,36,48,0.4)] animate-in fade-in slide-in-from-top-2 duration-200"
      >
        <ul className="grid gap-1">
          {links.map((link) => (
            <li key={link.href}>
              <a
                href={link.href}
                onClick={closeMenu}
                className="flex items-center rounded-lg px-3 py-2.5 text-base font-medium text-foreground transition-colors hover:bg-muted"
              >
                {link.label}
              </a>
            </li>
          ))}
        </ul>
      </nav>
    </details>
  );
}
