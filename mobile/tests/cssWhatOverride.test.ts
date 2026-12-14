// package.json overrides css-what to 8 (the release with the security fixes)
// although react-native-svg's css-select 5 asks for css-what ^6. This loads
// css-select exactly as react-native-svg resolves it and checks the selectors
// its <style> inlining relies on still match.
import { createRequire } from "node:module";
import { describe, expect, it } from "vitest";

const fromSvg = createRequire(require.resolve("react-native-svg/package.json"));
const fromCssSelect = createRequire(fromSvg.resolve("css-select"));
const cssSelect = fromSvg("css-select") as typeof import("css-select");

type Node = {
  type: "tag";
  name: string;
  attribs: Record<string, string>;
  children: Node[];
  parent: Node | null;
};

function tag(name: string, attribs: Record<string, string>, children: Node[] = []): Node {
  const node: Node = { type: "tag", name, attribs, children, parent: null };
  for (const child of children) child.parent = node;
  return node;
}

const icon = tag("svg", {}, [
  tag("g", { class: "stroke primary", id: "outline" }, [
    tag("path", { d: "M0 0", fill: "red" }),
    tag("path", { d: "M1 1", class: "muted" }),
  ]),
  tag("circle", { r: "4", "data-state": "on" }),
]);

const select = (query: string) =>
  cssSelect.selectAll(query, icon as never, { xmlMode: true }) as unknown as Node[];

describe("css-select under the css-what override", () => {
  it("resolves css-what 8 from react-native-svg's css-select", () => {
    const version = (fromCssSelect("css-what/package.json") as { version: string }).version;
    expect(version.split(".")[0]).toBe("8");
  });

  it("matches the selector kinds SVG <style> blocks use", () => {
    expect(select("path")).toHaveLength(2);
    expect(select(".primary > path")).toHaveLength(2);
    expect(select("#outline path:not(.muted)").map((n) => n.attribs.d)).toEqual(["M0 0"]);
    expect(select("path[fill=red]").map((n) => n.attribs.d)).toEqual(["M0 0"]);
    expect(select('circle[data-state="on"]')).toHaveLength(1);
    expect(select("g.stroke.primary path, circle")).toHaveLength(3);
    expect(select("rect")).toHaveLength(0);
  });
});
