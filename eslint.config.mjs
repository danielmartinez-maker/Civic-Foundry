import js from "@eslint/js";

export default [
  {
    ignores: [
      "dist/**",
      "node_modules/**",
      ".worktrees/**",
      "test-artifacts/**",
      "engine/**",
    ],
  },
  {
    files: ["**/*.mjs"],
    rules: {
      ...js.configs.recommended.rules,
      // Browser, Node and Electron names are not told apart here.
      "no-undef": "off",
      "no-eval": "error",
      "no-new-func": "error",
      // `build.mjs` reports both errors in one.
      "preserve-caught-error": "off",
      "prefer-const": "error",
      "no-unused-vars": ["error", { argsIgnorePattern: "^_" }],
      eqeqeq: "error",
      "no-else-return": "error",
      // The worst that is left. Lower them, and never raise them.
      complexity: ["error", 18],
      "max-depth": ["error", 4],
      "max-params": ["error", 4],
    },
  },
  {
    // Still worse than that.
    files: ["desktop/hardware-tiers.mjs", "scripts/repository-policy.mjs"],
    rules: { complexity: "off" },
  },
];
