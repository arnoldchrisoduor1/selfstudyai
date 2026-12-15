import path from "node:path";
import { fileURLToPath } from "node:url";

/** @type {import('next').NextConfig} */
const basePath = process.env.NEXT_PUBLIC_BASE_PATH || "";
const rootDirRaw = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
// Windows: C:\ vs c:\ splits the module graph (duplicate ToastContext / hooks).
const rootDir =
  process.platform === "win32"
    ? rootDirRaw.replace(/^([A-Z]):/, (_, drive) => `${drive.toLowerCase()}:`)
    : rootDirRaw;

const nextConfig = {
  output: "export",
  ...(basePath ? { basePath } : {}),
  images: { unoptimized: true },
  trailingSlash: true,
  reactStrictMode: true,
  transpilePackages: ["@self-study/ui"],
  webpack: (config) => {
    // One React + one UI source tree, stable drive-letter casing.
    config.resolve.alias = {
      ...config.resolve.alias,
      react: path.join(rootDir, "node_modules/react"),
      "react-dom": path.join(rootDir, "node_modules/react-dom"),
      "framer-motion": path.join(rootDir, "node_modules/framer-motion"),
      "@self-study/ui": path.join(rootDir, "packages/ui/src"),
    };
    return config;
  },
};

export default nextConfig;
