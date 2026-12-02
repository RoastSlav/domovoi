import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it, vi } from "vitest";
import { InstallPage } from "./InstallPage";
import { JobPage } from "./JobPage";
import { PackagePage } from "./PackagePage";
import { PackagesPage } from "./PackagesPage";
import { copy, detail, host, job, mockApi, pkg, plan, renderAt, status, target } from "./testing";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const routes = [
  { path: "/packages", element: <PackagesPage /> },
  { path: "/packages/jobs/:id", element: <JobPage /> },
  { path: "/packages/:name/:version", element: <PackagePage /> },
  { path: "/packages/:name/:version/install", element: <InstallPage kind="install" /> },
];

type Init = { params?: { query?: Record<string, unknown> }; body?: unknown };

describe("PackagesPage", () => {
  it("puts running jobs first, then the store and finished jobs", async () => {
    const running = job([target({ status: "transferring", finished_at: null })], {
      id: "job-2",
      status: "running",
    });
    mockApi((path, init) => {
      const query = (init as Init | undefined)?.params?.query ?? {};
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "GET /api/v1/packages") return { body: [pkg()] };
      if (path === "GET /api/v1/packages/jobs") {
        return { body: { items: query.status === "active" ? [running] : [job([target()])] } };
      }
      if (path === "GET /api/v1/hosts/{name}/packages") {
        return { body: { host_id: "id-nas", observed_at: null, entries: [] } };
      }
      return { body: [host("nas")] };
    });
    const { container } = renderAt("/packages", routes);
    const runningTable = await screen.findByRole("table", { name: "Running jobs" });
    expect(within(runningTable).getByText("Running")).toBeInTheDocument();
    expect(within(runningTable).getByText("0 of 1 host done")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "backup-tools" })).toHaveAttribute(
      "href",
      "/packages/backup-tools/1.2.0",
    );
    const finished = screen.getByRole("table", { name: "Finished jobs" });
    expect(within(finished).getByText("Done")).toBeInTheDocument();
    expect(screen.getByText("owner laptop", { selector: "dd" })).toBeInTheDocument();
    const results = await axe.run(container, { rules: { "color-contrast": { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it("shows what is installed on every host, each with its skills switch", async () => {
    mockApi((path, init) => {
      const name = (init as { params?: { path?: { name?: string } } } | undefined)?.params?.path
        ?.name;
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "GET /api/v1/packages") return { body: [pkg(), pkg({ version: "0.9.0" })] };
      if (path === "GET /api/v1/packages/jobs") return { body: { items: [] } };
      if (path === "GET /api/v1/hosts/{name}/packages") {
        const entries = name === "nas" ? [copy()] : [copy({ skills_enabled: true })];
        return { body: { host_id: `id-${name}`, observed_at: null, entries } };
      }
      return { body: [host("nas"), host("pi")] };
    });
    renderAt("/packages", routes);
    const section = (await screen.findByRole("heading", { name: /^Installed/ })).closest(
      "section",
    )!;
    expect(await within(section).findByText("pi")).toBeInTheDocument();
    expect(within(section).getByRole("button", { name: "Switch skills on…" })).toBeInTheDocument();
    expect(within(section).getByRole("button", { name: "Switch skills off…" })).toBeInTheDocument();
    const store = screen.getByRole("table", { name: "Imported packages" });
    expect(within(store).getByText(/on nas, pi/)).toBeInTheDocument();
    expect(within(store).getByText(/not installed/)).toBeInTheDocument();
  });

  it("shows the newest packages first, the rest on Show all, and narrows to a typed name", async () => {
    const many = Array.from({ length: 12 }, (_, i) =>
      pkg({ name: `tool-${i}`, imported_at: new Date(Date.now() - i * 60_000).toISOString() }),
    );
    mockApi((path) => {
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "GET /api/v1/packages") return { body: many };
      if (path === "GET /api/v1/packages/jobs") return { body: { items: [] } };
      if (path === "GET /api/v1/hosts/{name}/packages") {
        return { body: { host_id: "id-nas", observed_at: null, entries: [] } };
      }
      return { body: [host("nas")] };
    });
    renderAt("/packages", routes);
    const store = await screen.findByRole("table", { name: "Imported packages" });
    expect(within(store).getAllByRole("link")).toHaveLength(8);
    await userEvent.click(screen.getByRole("button", { name: "Show all 12 packages" }));
    expect(
      within(screen.getByRole("table", { name: "Imported packages" })).getAllByRole("link"),
    ).toHaveLength(12);
    await userEvent.type(screen.getByRole("searchbox", { name: "Find a package" }), "tool-11");
    const narrowed = screen.getByRole("table", { name: "Imported packages" });
    expect(
      within(narrowed)
        .getAllByRole("link")
        .map((a) => a.textContent),
    ).toEqual(["tool-11"]);
  });

  it("keeps everything readable when packages are off, and says where to switch them on", async () => {
    mockApi((path) => {
      if (path === "GET /api/v1/packages/status") return { body: status({ enabled: false }) };
      if (path === "GET /api/v1/packages") return { body: [pkg()] };
      if (path === "GET /api/v1/packages/jobs") return { body: { items: [] } };
      return { body: [] };
    });
    renderAt("/packages", routes);
    expect(await screen.findByText(/Packages are switched off on this hub/)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "backup-tools" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Import a package…" })).toBeDisabled();
  });

  it("imports the archive and its signature together", async () => {
    const calls = mockApi((path) => {
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "GET /api/v1/packages") return { body: [] };
      if (path === "GET /api/v1/packages/jobs") return { body: { items: [] } };
      if (path === "POST /api/v1/packages/import") return { status: 201, body: pkg() };
      return { body: [] };
    });
    renderAt("/packages", routes);
    await userEvent.click(await screen.findByRole("button", { name: "Import a package…" }));
    const archive = new File(["zst"], "backup-tools-1.2.0.tar.zst");
    const signature = new File(["sig"], "backup-tools-1.2.0.sig.toml");
    await userEvent.upload(screen.getByLabelText("Package archive"), archive);
    await userEvent.upload(screen.getByLabelText("Signature file"), signature);
    await userEvent.click(screen.getByRole("button", { name: "Import" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Imported backup-tools 1.2.0.");
    const [, init] = calls.post.mock.calls.find(([p]) => p === "/api/v1/packages/import")!;
    const form = (init as { body: FormData }).body;
    expect((form.get("archive") as File).name).toBe("backup-tools-1.2.0.tar.zst");
    expect((form.get("signature") as File).name).toBe("backup-tools-1.2.0.sig.toml");
  });
});

describe("PackagePage", () => {
  it("switches a package's skills on only with the name typed and the password", async () => {
    const calls = mockApi((path) => {
      if (path === "GET /api/v1/packages/{name}/{version}") return { body: detail() };
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "GET /api/v1/packages/jobs") return { body: { items: [] } };
      if (path === "GET /api/v1/hosts/{name}/packages") {
        return { body: { host_id: "id-nas", observed_at: null, entries: [copy()] } };
      }
      if (path === "PUT /api/v1/hosts/{name}/packages/{package}/skills") {
        return {
          body: {
            name: "backup-tools",
            version: "1.2.0",
            enabled: true,
            changed: true,
            plan_hash: "f",
          },
        };
      }
      return { body: [host("nas")] };
    });
    renderAt("/packages/backup-tools/1.2.0", routes);
    expect(await screen.findByText("Skills off")).toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: "Switch skills on…" }));
    const card = screen.getByRole("group", { name: "Switch the package's skills on" });
    const go = within(card).getByRole("button", { name: "Switch on" });
    expect(go).toBeDisabled();
    await userEvent.type(within(card).getByLabelText(/to confirm/), "backup-tools");
    expect(go).toBeDisabled();
    await userEvent.type(within(card).getByLabelText("Your password"), "secret");
    await userEvent.click(go);
    const [, init] = calls.put.mock.calls[0]!;
    expect((init as Init).body).toEqual({
      version: "1.2.0",
      enabled: true,
      confirm_text: "backup-tools",
      password: "secret",
    });
  });
});

describe("Installing", () => {
  it("plans for the chosen hosts and approves exactly that plan", async () => {
    const calls = mockApi((path) => {
      if (path === "GET /api/v1/packages/{name}/{version}") return { body: detail({ hosts: [] }) };
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "POST /api/v1/packages/jobs/plan") return { body: plan(["nas"]) };
      if (path === "POST /api/v1/packages/jobs") return { status: 202, body: job([target()]) };
      if (path === "GET /api/v1/packages/jobs/{id}") return { body: job([target()]) };
      return { body: [host("nas"), host("pi")] };
    });
    renderAt("/packages/backup-tools/1.2.0/install", routes);
    await userEvent.click(await screen.findByRole("checkbox", { name: /nas/ }));
    await userEvent.click(screen.getByRole("button", { name: "Review the plan" }));
    expect(await screen.findByText("Available")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Continue to approve" }));
    await userEvent.type(screen.getByLabelText(/to confirm/), "backup-tools");
    await userEvent.type(screen.getByLabelText("Your password"), "secret");
    await userEvent.click(screen.getByRole("button", { name: "Approve" }));
    expect(
      await screen.findByRole("heading", { name: /Install backup-tools/ }),
    ).toBeInTheDocument();
    const create = calls.post.mock.calls.find(([p]) => p === "/api/v1/packages/jobs")!;
    expect((create[1] as Init).body).toMatchObject({
      kind: "install",
      host_ids: ["id-nas"],
      plan_hash: "d".repeat(64),
      confirm_text: "backup-tools",
      password: "secret",
    });
  });

  it("asks to review again when the plan changed", async () => {
    mockApi((path) => {
      if (path === "GET /api/v1/packages/{name}/{version}") return { body: detail({ hosts: [] }) };
      if (path === "GET /api/v1/packages/status") return { body: status() };
      if (path === "POST /api/v1/packages/jobs/plan") return { body: plan(["nas"]) };
      if (path === "POST /api/v1/packages/jobs") {
        return { status: 409, body: { error: "plan_changed", message: "The plan changed." } };
      }
      return { body: [host("nas")] };
    });
    renderAt("/packages/backup-tools/1.2.0/install", routes);
    await userEvent.click(await screen.findByRole("checkbox", { name: /nas/ }));
    await userEvent.click(screen.getByRole("button", { name: "Review the plan" }));
    await userEvent.click(await screen.findByRole("button", { name: "Continue to approve" }));
    await userEvent.type(screen.getByLabelText(/to confirm/), "backup-tools");
    await userEvent.type(screen.getByLabelText("Your password"), "secret");
    await userEvent.click(screen.getByRole("button", { name: "Approve" }));
    expect(await screen.findByText("The plan changed.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Review the new plan" })).toBeInTheDocument();
  });
});

describe("JobPage", () => {
  it("offers Retry on a failed host and Cancel on a queued one, and retries that host's plan", async () => {
    const failed = target({
      status: "failed",
      failure: { code: "untrusted_key", message: "The host does not trust the signer." },
    });
    const queued = target({
      id: "t-2",
      host_id: "id-pi",
      host_name: "pi",
      status: "queued",
      started_at: null,
      finished_at: null,
      plan_hash: "9".repeat(64),
    });
    const calls = mockApi((path) => {
      if (path === "GET /api/v1/packages/jobs/{id}") {
        return { body: job([failed, queued], { status: "running" }) };
      }
      if (path === "GET /api/v1/packages/status") return { body: status() };
      return { body: job([failed, queued]) };
    });
    renderAt("/packages/jobs/job-1", routes);
    expect(await screen.findByText("The host does not trust the signer.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Retry…" }));
    const card = screen.getByRole("group", { name: "Retry on this host" });
    await userEvent.type(within(card).getByLabelText(/to confirm/), "backup-tools");
    await userEvent.type(within(card).getByLabelText("Your password"), "secret");
    await userEvent.click(within(card).getByRole("button", { name: "Approve the retry" }));
    const retry = calls.post.mock.calls.find(([p]) => String(p).endsWith("/retry"))!;
    expect((retry[1] as Init & { params: { path: unknown } }).params.path).toEqual({
      id: "job-1",
      host_id: "id-nas",
    });
    expect((retry[1] as Init).body).toMatchObject({ plan_hash: "b".repeat(64) });
  });

  it("reads package data again once a running job finishes", async () => {
    let reads = 0;
    const calls = mockApi((path) => {
      if (path === "GET /api/v1/packages/jobs/{id}") {
        reads += 1;
        return reads === 1
          ? {
              body: job([target({ status: "dispatched", finished_at: null })], {
                status: "running",
              }),
            }
          : { body: job([target()]) };
      }
      if (path === "GET /api/v1/packages/status") return { body: status() };
      return { body: [] };
    });
    renderAt("/packages/jobs/job-1", routes);
    expect(await screen.findByText("Installing")).toBeInTheDocument();
    expect((await screen.findAllByText("Done", {}, { timeout: 4000 })).length).toBeGreaterThan(0);
    await vi.waitFor(() =>
      expect(
        calls.get.mock.calls.filter(([p]) => p === "/api/v1/packages/status").length,
      ).toBeGreaterThan(1),
    );
  });
});
