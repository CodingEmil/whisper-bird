import { defineConfig } from "@playwright/test";
import base from "../playwright.config";

/** `bun run shots`: Bildschirmfotos der README. Kein Test, deshalb nicht unter tests/. */
export default defineConfig({ ...base, testDir: ".", testMatch: "readme-shots.ts", workers: 1 });
