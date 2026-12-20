import { defineConfig } from "vitest/config";

// Unit tests: pure logic only (the grid, the Space types against Rust's
// schema). Screens are checked in the running app and the prototype.
export default defineConfig({
  test: {
    include: ["src/**/*.test.ts", "prototype/**/*.test.ts"],
    environment: "node",
    // Read by themes.test.ts; stylesheets are otherwise left empty.
    css: { include: [/tokens\.css/] },
  },
});
