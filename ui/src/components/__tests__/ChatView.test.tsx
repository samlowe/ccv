import { describe, it, expect } from "vitest";
import { detectContentFormat } from "../ChatView";

describe("detectContentFormat", () => {
  it("detects valid JSON objects", () => {
    expect(detectContentFormat('{"key": "value"}')).toBe("json");
  });

  it("detects valid JSON arrays", () => {
    expect(detectContentFormat("[1, 2, 3]")).toBe("json");
  });

  it("does not classify invalid JSON as json", () => {
    expect(detectContentFormat("{not json}")).not.toBe("json");
  });

  it("detects XML content", () => {
    expect(detectContentFormat("<root><child>text</child></root>")).toBe("xml");
  });

  it("detects unified diff format", () => {
    const diff = `diff --git a/file.txt b/file.txt
--- a/file.txt
+++ b/file.txt
@@ -1,3 +1,3 @@
 line1
-old
+new
 line3`;
    expect(detectContentFormat(diff)).toBe("diff");
  });

  it("detects grep/ripgrep output as grep (not diff)", () => {
    const grepOutput = `10:function hello() {
11-  return "world";
12:}
13-
14:export default hello;`;
    expect(detectContentFormat(grepOutput)).toBe("grep");
  });

  it("does not classify fewer than 3 grep-like lines as grep", () => {
    const fewLines = `10:hello
11:world`;
    expect(detectContentFormat(fewLines)).not.toBe("grep");
  });

  it("detects markdown with multiple patterns", () => {
    const md = `# Heading

**bold text** and a [link](http://example.com)

- list item`;
    expect(detectContentFormat(md)).toBe("markdown");
  });

  it("returns plain for simple text", () => {
    expect(detectContentFormat("just some plain text")).toBe("plain");
  });

  it("prioritizes diff over grep when diff headers present", () => {
    const diff = `--- a/file.txt
+++ b/file.txt
@@ -1,3 +1,3 @@
10:old line
11:new line
12:another`;
    expect(detectContentFormat(diff)).toBe("diff");
  });
});
