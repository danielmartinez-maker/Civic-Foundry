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
    },
  },
];
