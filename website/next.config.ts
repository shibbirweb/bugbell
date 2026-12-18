import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  output: "export",
  basePath: "/bugbell",
  trailingSlash: true,
  agentRules: false,
  images: {
    unoptimized: true,
  },
  env: {
    NEXT_PUBLIC_BASE_PATH: "/bugbell",
  },
  experimental: {
    agentUpgrade: false,
  },
};

export default nextConfig;
