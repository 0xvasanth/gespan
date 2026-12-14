import { act, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { DocumentScreen } from "@/features/files/DocumentScreen";

const desktop = vi.hoisted(() => ({ command: vi.fn(), readable: true }));
vi.mock("@/features/connection/ConnectionProvider", () => ({
  useConnection: () => ({ command: desktop.command }),
  usePilotDocuments: () => desktop.readable,
}));
vi.mock("expo-router", () => ({ router: { back: vi.fn() }, Stack: { Screen: () => null } }));
vi.mock("react-native-gesture-handler", () => ({
  GestureHandlerRootView: ({ children }: { children?: ReactNode }) => <div>{children}</div>,
}));
vi.mock("react-native", () => {
  const Box = ({ children }: { children?: ReactNode }) => <div>{children}</div>;
  return {
    View: Box,
    ScrollView: Box,
    Text: ({ children }: { children?: ReactNode }) => <span>{children}</span>,
    ActivityIndicator: () => <i>loading</i>,
  };
});
vi.mock("@/features/visuals/VisualTree", () => ({ VisualTree: () => null }));
vi.mock("@/features/sessions/Markdown", () => ({
  Markdown: ({ text }: { text: string }) => <p>{text}</p>,
}));
vi.mock("@/ui/theme", () => ({
  themedStyles: () => () => ({}),
  useColors: () => new Proxy({}, { get: () => "#000" }),
}));
vi.mock("@/features/files/codeScreen", () => ({
  CodeHeaderTitle: () => null,
  HeaderBlur: () => null,
  HeaderButton: () => null,
}));
vi.mock("@/features/files/FileMissing", () => ({
  FileMissing: ({ message }: { message: string }) => <strong>{message}</strong>,
}));
(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean })
  .IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
const render = () =>
  act(async () => {
    root.render(<DocumentScreen documentId="doc-1" title="Plan" />);
    await Promise.resolve();
  });
beforeEach(() => {
  vi.clearAllMocks();
  desktop.readable = true;
  desktop.command.mockResolvedValue({ title: "Plan", kind: "markdown", body: "Ship it" });
  container = document.createElement("div");
  root = createRoot(container);
});
afterEach(() => act(() => root.unmount()));

it("reads the document from a desktop that sends documents", async () => {
  await render();
  expect(desktop.command).toHaveBeenCalledWith("pilot.document", { documentId: "doc-1" });
  expect(container.textContent).toContain("Ship it");
});

it("says where to read it, and never asks, when the desktop doesn't send documents", async () => {
  desktop.readable = false;
  await render();
  expect(desktop.command).not.toHaveBeenCalled();
  expect(container.textContent).toContain("Open this document on your desktop.");
});

it("stops showing a loaded document once the desktop no longer sends them", async () => {
  await render();
  expect(container.textContent).toContain("Ship it");
  desktop.readable = false;
  await render();
  expect(container.textContent).not.toContain("Ship it");
  expect(container.textContent).toContain("Open this document on your desktop.");
});

it("starts clean when the desktop sends documents again", async () => {
  await render();
  desktop.readable = false;
  await render();
  desktop.command.mockReturnValue(new Promise(() => {}));
  desktop.readable = true;
  await render();
  expect(container.textContent).not.toContain("Ship it");
  expect(container.textContent).toContain("loading");
});
