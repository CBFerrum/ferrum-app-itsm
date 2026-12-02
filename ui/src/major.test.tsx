// @vitest-environment jsdom
// A major incident's bridge and its review, over a fake server answering as the server does: the bridge shows as a link that
// opens apart from the page, the declare dialog sends it, and a resolved declared incident offers to start its review, which
// opens the review the server made or found.

import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act } from "react";
import { MemoryRouter, Route, Routes } from "react-router";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createRoot } from "react-dom/client";
import { MajorRoute } from "./Major";
import { byText, draw, fakeServer, settle, until } from "./testkit";

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.innerHTML = "";
});

const incident = { id: "i1", number: "INC-1", title: "Payments are down", status: "In Progress", priority: "P1", major: true, service: "s1", _titles: { service: "Payments" } };
const routes = (inc: Record<string, unknown>, write = true): [string, string, unknown, number?][] => [
  ["GET", "/api/auth/me", { tenant: "t", user: { id: "u1", email: "ana@x.test", full_name: "Ana", is_admin: false, roles: ["Service Desk"] } }],
  ["GET", "/api/meta", { entities: [{ name: "Incident", permissions: { read: "all", write: write ? "all" : "none", create: "all" } }] }],
  ["GET", "/api/v1/ItNote", { rows: [] }],
  ["GET", "/api/v1/ConfigurationItem/s1", { id: "s1", ci_name: "Payments", subscribers: [{ subscriber: "ops@x.test" }] }],
  ["GET", "/api/v1/Incident/i1", inc],
];

describe("a major incident's bridge", () => {
  it("shows the bridge as a link that opens apart from the page", async () => {
    fakeServer(routes({ ...incident, major_declared: true, comms_plan: "Hourly", bridge_url: "https://meet.example/x" }));
    const host = await draw(<MajorRoute />, "/major/:id", "/major/i1");
    await until(() => (host.textContent ?? "").includes("Bridge"));
    const link = [...host.querySelectorAll("a")].find((a) => a.getAttribute("href") === "https://meet.example/x");
    expect(link?.getAttribute("rel")).toBe("noopener noreferrer");
    expect(link?.getAttribute("target")).toBe("_blank");
  });

  it("shows no link for an address that is not https", async () => {
    fakeServer(routes({ ...incident, major_declared: true, comms_plan: "Hourly", bridge_url: "javascript:alert(1)" }));
    const host = await draw(<MajorRoute />, "/major/:id", "/major/i1");
    await until(() => (host.textContent ?? "").includes("Updates sent"));
    expect([...host.querySelectorAll("a")].some((a) => (a.getAttribute("href") ?? "").startsWith("javascript"))).toBe(false);
  });

  it("sends the bridge with the declaration", async () => {
    const server = fakeServer([["POST", "/api/v1/Incident/i1/actions/declare_major", { status: "In Progress" }], ...routes(incident)]);
    const host = await draw(<MajorRoute />, "/major/:id", "/major/i1");
    await until(() => !!byText(host, "button", "Declare a major incident"));
    await act(async () => byText(host, "button", "Declare a major incident")?.click());
    await settle();
    const user = userEvent.setup();
    await act(async () => user.type(host.querySelector<HTMLTextAreaElement>("#ask-plan")!, "Hourly"));
    await act(async () => user.type(host.querySelector<HTMLInputElement>("#ask-bridge")!, "https://meet.example/y"));
    await act(async () => byText(host, "button", "Declare it")?.click());
    await settle();
    expect(server.seen.find((s) => s.line.endsWith("declare_major"))?.body).toEqual({ plan: "Hourly", bridge: "https://meet.example/y" });
  });
});

describe("a major incident's review", () => {
  it("is offered only once a declared incident is resolved, to someone who may change it", async () => {
    fakeServer(routes({ ...incident, major_declared: true, comms_plan: "Hourly" }));
    let host = await draw(<MajorRoute />, "/major/:id", "/major/i1");
    await until(() => !!byText(host, "button", "Send an update"));
    expect(byText(host, "button", "Start the review")).toBeUndefined();
    document.body.innerHTML = "";
    vi.unstubAllGlobals();
    fakeServer(routes({ ...incident, status: "Resolved", resolution: "Rolled back" }));
    host = await draw(<MajorRoute />, "/major/:id", "/major/i1");
    await until(() => (host.textContent ?? "").includes("This incident is resolved"));
    expect(byText(host, "button", "Start the review")).toBeUndefined();
    document.body.innerHTML = "";
    vi.unstubAllGlobals();
    fakeServer(routes({ ...incident, status: "Resolved", major_declared: true, resolution: "Rolled back" }, false));
    host = await draw(<MajorRoute />, "/major/:id", "/major/i1");
    await until(() => (host.textContent ?? "").includes("This incident is resolved"));
    expect(byText(host, "button", "Start the review")).toBeUndefined();
  });

  it("starts it and opens the review", async () => {
    const server = fakeServer([
      ["POST", "/api/v1/Incident/i1/actions/open_review", { status: "Resolved" }],
      ["GET", "/api/v1/MajorReview", { rows: [{ id: "r9", incident: "i1", status: "Draft" }] }],
      ...routes({ ...incident, status: "Resolved", major_declared: true, resolution: "Rolled back" }),
    ]);
    const host = document.createElement("div");
    document.body.append(host);
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: 0 } } });
    await act(async () => {
      createRoot(host).render(
        <QueryClientProvider client={qc}>
          <MemoryRouter initialEntries={["/major/i1"]}>
            <Routes>
              <Route path="/major/:id" element={<MajorRoute />} />
              <Route path="/e/MajorReview/:id" element={<p>the review page</p>} />
            </Routes>
          </MemoryRouter>
        </QueryClientProvider>,
      );
    });
    await until(() => !!byText(host, "button", "Start the review"));
    await act(async () => byText(host, "button", "Start the review")?.click());
    await until(() => (host.textContent ?? "").includes("the review page"));
    expect(server.seen.some((s) => s.line.startsWith("POST /api/v1/Incident/i1/actions/open_review"))).toBe(true);
    expect(server.seen.some((s) => s.line.startsWith("GET /api/v1/MajorReview"))).toBe(true);
  });
});
