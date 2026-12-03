import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SettingsContext, type SettingsState } from "./context";
import { ModelList } from "./ModelList";

afterEach(cleanup);

function state(fields: Record<string, string> = {}): SettingsState {
  return {
    summary: {} as SettingsState["summary"],
    editable: {
      revision: 1,
      values: { llm: { primary: { model: "m-1" } } },
      fields,
      issues: [],
      last_apply: null,
    } as unknown as SettingsState["editable"],
    schema: {},
    drafts: {},
    problems: {},
    set: vi.fn(),
    undo: vi.fn(),
  };
}

const many = Array.from({ length: 10 }, (_, i) => `m-${i + 1}`);

describe("ModelList", () => {
  it("marks the model in use, fills the field on Use, and filters a long list", async () => {
    const s = state();
    const user = userEvent.setup();
    render(
      <SettingsContext.Provider value={s}>
        <ModelList path="llm.primary.model" models={many} />
      </SettingsContext.Provider>,
    );
    expect(screen.getByText(/It offers 10 models/)).toBeInTheDocument();
    const inUse = screen.getByRole("button", { pressed: true });
    expect(inUse).toHaveTextContent("m-1");
    expect(inUse).toHaveTextContent("In use");
    await user.click(screen.getByRole("button", { name: /^m-3/ }));
    expect(s.set).toHaveBeenCalledWith("llm.primary.model", "m-3");
    await user.type(screen.getByLabelText("Filter the models"), "m-10");
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
    await user.clear(screen.getByLabelText("Filter the models"));
    await user.type(screen.getByLabelText("Filter the models"), "nope");
    expect(screen.getByText("No model matches “nope”.")).toBeInTheDocument();
  });

  it("only shows the models, and says where, when Model is locked", () => {
    render(
      <SettingsContext.Provider value={state({ "llm.primary.model": "file" })}>
        <ModelList path="llm.primary.model" models={["m-1", "m-2"]} />
      </SettingsContext.Provider>,
    );
    expect(screen.getByText(/Model is set in hub.toml/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^m-2/ })).toBeDisabled();
    expect(screen.queryByLabelText("Filter the models")).not.toBeInTheDocument();
  });
});
