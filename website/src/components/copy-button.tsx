"use client";

import { Check, Copy } from "lucide-react";
import { useState } from "react";

export function CopyButton({ text }: { text: string }) {
  const [isCopied, setIsCopied] = useState(false);

  async function copyText() {
    await navigator.clipboard.writeText(text);
    setIsCopied(true);
    window.setTimeout(() => {
      setIsCopied(false);
    }, 1600);
  }

  return (
    <button
      type="button"
      onClick={copyText}
      className="inline-flex size-8 items-center justify-center rounded-md text-white/60 transition-colors hover:bg-white/10 hover:text-white"
      aria-label={isCopied ? "Copied" : "Copy command"}
    >
      {isCopied ? <Check className="size-4" /> : <Copy className="size-4" />}
    </button>
  );
}
