import { describe, expect, it } from "vitest";
import { stackFor } from "./fonts";

describe("stackFor", () => {
  // Catches a curated choice losing its fallbacks, as Segoe UI Variable on older Windows.
  it("keeps a curated family's own stack", () => {
    expect(stackFor("Segoe UI Variable Text", false)).toBe(
      '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
    );
  });

  // Catches a family name from the settings file closing the quote and adding CSS.
  it("escapes an installed family's quotes", () => {
    expect(stackFor('Evil", url(x)', false)).toBe(
      '"Evil\\22 , url(x)", "Segoe UI", system-ui, sans-serif',
    );
  });
});
