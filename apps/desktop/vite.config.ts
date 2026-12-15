import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: { host: "127.0.0.1", port: 7320, strictPort: true },
  // Tauri 生产构建
  clearScreen: false,
  build: { target: "es2022" },
});
