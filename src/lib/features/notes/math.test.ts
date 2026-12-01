import { expect, test } from "vitest";
import { allowedMathAttribute, allowedMathElement } from "./math";

const mathNamespace = "http://www.w3.org/1998/Math/MathML";

test("the MathML element allowlist admits fractions", () => {
  expect(allowedMathElement(mathNamespace, "mfrac")).toBe(true);
});

test.each(["maction", "annotation-xml", "mglyph"])("MathML %s is excluded", (name) => {
  expect(allowedMathElement(mathNamespace, name)).toBe(false);
});

test("an allowed element name still requires the MathML namespace", () => {
  expect(allowedMathElement("http://www.w3.org/1999/xhtml", "math")).toBe(false);
});

test("the MathML attribute allowlist admits fraction line thickness", () => {
  expect(allowedMathAttribute("linethickness")).toBe(true);
});

test.each(["style", "id", "href", "xlink:href", "src", "onload"])(
  "the MathML attribute allowlist excludes %s",
  (name) => expect(allowedMathAttribute(name)).toBe(false),
);
