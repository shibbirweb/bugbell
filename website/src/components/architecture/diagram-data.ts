export type TileCategory = "external" | "process" | "screen" | "file";

export const diagramDescription =
  "Bugbell's poller fetches the Sentry issues assigned to you, saves them in its state file and rings the menu bar. You pick an action in the Issue window and Bugbell opens Claude Code in a terminal in the mapped repo. A Claude session can also ask Bugbell through its MCP server, which fetches from Sentry and updates the same state file.";

export const diagramCaption = "Click a case to play it step by step. Bugbell only reads from Sentry and keeps your token in the system keychain.";

export const iconPaths: Record<string, string> = {
  "i-user": "<circle cx=\"12\" cy=\"8\" r=\"4\"/><path d=\"M6 21v-2a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v2\"/>",
  "i-desktop": "<rect x=\"3\" y=\"4\" width=\"18\" height=\"12\" rx=\"1\"/><path d=\"M7 20h10M9 16v4M15 16v4\"/>",
  "i-api": "<path d=\"M8 4a2 2 0 0 0-2 2v3a2 3 0 0 1-2 3a2 3 0 0 1 2 3v3a2 2 0 0 0 2 2M16 4a2 2 0 0 1 2 2v3a2 3 0 0 0 2 3a2 3 0 0 0-2 3v3a2 2 0 0 1-2 2\"/>",
  "i-worker": "<rect x=\"5\" y=\"5\" width=\"14\" height=\"14\" rx=\"1\"/><rect x=\"9\" y=\"9\" width=\"6\" height=\"6\"/><path d=\"M3 10h2M3 14h2M10 3v2M14 3v2M21 10h-2M21 14h-2M14 21v-2M10 21v-2\"/>",
  "i-scheduler": "<circle cx=\"12\" cy=\"12\" r=\"9\"/><path d=\"M12 7v5l3 3\"/>",
  "i-message": "<path d=\"M8 9h8M8 13h6M18 4a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3h-5l-5 3v-3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3h12z\"/>",
  "i-cloud": "<path d=\"M7 18a4.5 4.5 0 0 1-.5-9 5.5 5.5 0 0 1 10.6 1.5H18a3.75 3.75 0 0 1 0 7.5H7z\"/>",
  "i-ci": "<circle cx=\"7\" cy=\"18\" r=\"2\"/><circle cx=\"7\" cy=\"6\" r=\"2\"/><circle cx=\"17\" cy=\"6\" r=\"2\"/><path d=\"M7 8v8M17 8v1a5 5 0 0 1-5 5H9a2 2 0 0 0-2 2\"/>",
  "i-file": "<path d=\"M14 3v4a1 1 0 0 0 1 1h4M17 21H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h7l5 5v11a2 2 0 0 1-2 2z\"/>",
  "i-bell": "<path d=\"M10 5a2 2 0 1 1 4 0a7 7 0 0 1 4 6v3a4 4 0 0 0 2 3H4a4 4 0 0 0 2-3v-3a7 7 0 0 1 4-6M9 17v1a3 3 0 0 0 6 0v-1\"/>",
};

export const containers = [
  {
    id: "k-sentry",
    x: 40,
    y: 150,
    width: 130,
    height: 150,
    title: "Sentry",
    titleX: 52,
    titleY: 170,
  },
  {
    id: "k-bugbell",
    x: 240,
    y: 40,
    width: 350,
    height: 380,
    title: "Bugbell",
    titleX: 252,
    titleY: 60,
  },
];

export const tiles: {
  id: string;
  category: TileCategory;
  x: number;
  y: number;
  icon: string;
  label: {
    x: number;
    y: number;
    anchor: string;
    text: string;
  };
}[] = [
  {
    id: "t-sentry",
    category: "external",
    x: 85,
    y: 210,
    icon: "i-cloud",
    label: {
      x: 105,
      y: 264,
      anchor: "middle",
      text: "Sentry API",
    },
  },
  {
    id: "t-poller",
    category: "process",
    x: 310,
    y: 80,
    icon: "i-scheduler",
    label: {
      x: 330,
      y: 134,
      anchor: "middle",
      text: "Poller",
    },
  },
  {
    id: "t-tray",
    category: "screen",
    x: 490,
    y: 80,
    icon: "i-bell",
    label: {
      x: 510,
      y: 134,
      anchor: "middle",
      text: "Menu bar",
    },
  },
  {
    id: "t-state",
    category: "file",
    x: 400,
    y: 210,
    icon: "i-file",
    label: {
      x: 420,
      y: 264,
      anchor: "middle",
      text: "state.json",
    },
  },
  {
    id: "t-issue",
    category: "screen",
    x: 490,
    y: 210,
    icon: "i-desktop",
    label: {
      x: 510,
      y: 264,
      anchor: "middle",
      text: "Issue window",
    },
  },
  {
    id: "t-mcp",
    category: "process",
    x: 310,
    y: 340,
    icon: "i-api",
    label: {
      x: 330,
      y: 394,
      anchor: "middle",
      text: "bugbell mcp",
    },
  },
  {
    id: "t-you",
    category: "external",
    x: 660,
    y: 80,
    icon: "i-user",
    label: {
      x: 708,
      y: 100,
      anchor: "start",
      text: "You",
    },
  },
  {
    id: "t-claude-code",
    category: "external",
    x: 780,
    y: 210,
    icon: "i-worker",
    label: {
      x: 828,
      y: 230,
      anchor: "start",
      text: "Claude Code",
    },
  },
  {
    id: "t-session",
    category: "external",
    x: 660,
    y: 340,
    icon: "i-message",
    label: {
      x: 680,
      y: 394,
      anchor: "middle",
      text: "Claude session",
    },
  },
  {
    id: "t-repo",
    category: "external",
    x: 780,
    y: 340,
    icon: "i-ci",
    label: {
      x: 800,
      y: 394,
      anchor: "middle",
      text: "Your repo",
    },
  },
];

export const connections: {
  id: string;
  from: string;
  to: string;
  d: string;
  label?: {
    x: number;
    y: number;
    anchor: string;
    text: string;
  };
}[] = [
  {
    id: "c-poller-to-sentry",
    from: "t-poller",
    to: "t-sentry",
    d: "M310 100 H198 V224 H128",
    label: {
      x: 275,
      y: 90,
      anchor: "middle",
      text: "fetch",
    },
  },
  {
    id: "c-poller-to-state",
    from: "t-poller",
    to: "t-state",
    d: "M350 112 H420 V207",
    label: {
      x: 426,
      y: 165,
      anchor: "start",
      text: "saves",
    },
  },
  {
    id: "c-poller-to-tray",
    from: "t-poller",
    to: "t-tray",
    d: "M350 100 H487",
    label: {
      x: 420,
      y: 90,
      anchor: "middle",
      text: "notifies",
    },
  },
  {
    id: "c-tray-to-you",
    from: "t-tray",
    to: "t-you",
    d: "M530 100 H657",
    label: {
      x: 624,
      y: 90,
      anchor: "middle",
      text: "alert",
    },
  },
  {
    id: "c-you-to-issue",
    from: "t-you",
    to: "t-issue",
    d: "M660 112 H620 V224 H533",
  },
  {
    id: "c-issue-to-claude-code",
    from: "t-issue",
    to: "t-claude-code",
    d: "M530 238 H777",
    label: {
      x: 730,
      y: 228,
      anchor: "middle",
      text: "opens",
    },
  },
  {
    id: "c-claude-code-to-repo",
    from: "t-claude-code",
    to: "t-repo",
    d: "M800 250 V337",
    label: {
      x: 806,
      y: 294,
      anchor: "start",
      text: "runs in",
    },
  },
  {
    id: "c-you-to-session",
    from: "t-you",
    to: "t-session",
    d: "M680 120 V337",
    label: {
      x: 686,
      y: 180,
      anchor: "start",
      text: "asks",
    },
  },
  {
    id: "c-session-to-mcp",
    from: "t-session",
    to: "t-mcp",
    d: "M660 360 H353",
    label: {
      x: 470,
      y: 350,
      anchor: "middle",
      text: "MCP tools",
    },
  },
  {
    id: "c-session-to-repo",
    from: "t-session",
    to: "t-repo",
    d: "M700 360 H777",
    label: {
      x: 738,
      y: 350,
      anchor: "middle",
      text: "runs in",
    },
  },
  {
    id: "c-mcp-to-sentry",
    from: "t-mcp",
    to: "t-sentry",
    d: "M310 360 H212 V236 H128",
    label: {
      x: 275,
      y: 350,
      anchor: "middle",
      text: "fetch",
    },
  },
  {
    id: "c-mcp-to-state",
    from: "t-mcp",
    to: "t-state",
    d: "M330 340 V230 H397",
    label: {
      x: 336,
      y: 285,
      anchor: "start",
      text: "updates",
    },
  },
];

export const cases: {
  id: string;
  title: string;
  steps: {
    conn: string;
    caption: string;
  }[];
}[] = [
  {
    id: "new-issue",
    title: "A new issue is assigned to you",
    steps: [
      {
        conn: "c-poller-to-sentry",
        caption: "Every few minutes Bugbell asks Sentry for unresolved issues assigned to you, with your read-only token from the keychain.",
      },
      {
        conn: "c-poller-to-state",
        caption: "A new issue is saved as pending in state.json, so it is announced only once.",
      },
      {
        conn: "c-poller-to-tray",
        caption: "The menu bar count goes up and one desktop notification appears. No window opens by itself.",
      },
      {
        conn: "c-tray-to-you",
        caption: "You see the alert when it suits you, without losing your place in other work.",
      },
      {
        conn: "c-you-to-issue",
        caption: "You open Review issues, pick an action such as Fix it, and edit the prompt if you like.",
      },
      {
        conn: "c-issue-to-claude-code",
        caption: "Bugbell saves the prompt and opens a terminal running Claude Code with it. It can open Claude Desktop instead.",
      },
      {
        conn: "c-claude-code-to-repo",
        caption: "Claude starts in the repo mapped to the Sentry project and checks git status before touching anything.",
      },
    ],
  },
  {
    id: "ask-claude",
    title: "Ask Claude what's new",
    steps: [
      {
        conn: "c-you-to-session",
        caption: "In any Claude Code session you ask whether anything new is assigned to you on Sentry.",
      },
      {
        conn: "c-session-to-mcp",
        caption: "Claude calls Bugbell's MCP tools, served by the same app run as bugbell mcp.",
      },
      {
        conn: "c-mcp-to-sentry",
        caption: "check_now fetches your assigned issues with the same token and rules as the menu bar app.",
      },
      {
        conn: "c-mcp-to-state",
        caption: "It updates the shared state file, so the menu bar app sees the same list.",
      },
      {
        conn: "c-session-to-repo",
        caption: "Claude shows a short table, gets the prompt for the action you pick and follows it right there.",
      },
    ],
  },
];

export const legend: {
  category: TileCategory;
  text: string;
}[] = [
  {
    category: "external",
    text: "You, Sentry and Claude Code",
  },
  {
    category: "process",
    text: "Bugbell processes",
  },
  {
    category: "screen",
    text: "Bugbell windows",
  },
  {
    category: "file",
    text: "Local files",
  },
];
