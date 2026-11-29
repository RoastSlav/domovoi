import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { calls, failure, resetApi, route } from "../../test/apiMock";
import { renderAt } from "../../test/render";
import { routeSettingsPage, settings } from "../../test/settingsFixture";
import { SettingsPage } from "./SettingsPage";

vi.mock("../../api/client", () => import("../../test/apiMock"));
vi.mock("../../api/health", () => ({ waitForHealthy: () => Promise.resolve(true) }));

function renderSection(id: string) {
  return renderAt(`/settings/${id}`, "/settings/:section?", <SettingsPage />);
}

beforeEach(() => {
  resetApi();
  routeSettingsPage();
  route("GET /api/v1/settings", () => settings());
});

test("secret_inputs_never_prefill_and_send_keep_by_default", async () => {
  const user = userEvent.setup();
  route("PATCH /api/v1/settings", () => ({ revision: 4, restarting: true }));
  renderSection("discord");
  const discord = await screen.findByRole("region", { name: "Discord" });
  expect(within(discord).getByText("Set")).toBeVisible();
  expect(within(discord).queryByDisplayValue("[set]")).toBeNull();
  expect(within(discord).getByLabelText("Channel ID")).toHaveValue("1234567890123456789");

  await user.click(within(discord).getByRole("switch", { name: /Run the bot/ }));
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Back online")).toBeVisible();
  const sent = calls.find((c) => c.route === "PATCH /api/v1/settings");
  expect(sent?.init.body).toEqual({ base_revision: 3, changes: { discord: { enabled: true } } });
});

test("replacing_a_secret_reveals_an_empty_password_input", async () => {
  const user = userEvent.setup();
  renderSection("discord");
  const discord = await screen.findByRole("region", { name: "Discord" });
  await user.click(within(discord).getByRole("button", { name: "Replace Bot token" }));
  const input = within(discord).getByLabelText("Bot token");
  expect(input).toHaveValue("");
  expect(input).toHaveAttribute("type", "password");
});

test("discord_setup_explains_permissions_and_numeric_user_ids", async () => {
  renderSection("discord");
  const discord = await screen.findByRole("region", { name: "Discord" });
  expect(within(discord).getByRole("link", { name: "Discord developer portal" })).toHaveAttribute(
    "href",
    "https://discord.com/developers/applications",
  );
  expect(within(discord).getByRole("link", { name: "permissions documentation" })).toHaveAttribute(
    "href",
    "https://discord.com/developers/docs/topics/permissions",
  );
  expect(
    within(discord).getByText(/Create Public Threads and Send Messages in Threads/),
  ).toBeVisible();
  expect(within(discord).getByText(/Message Content Intent/)).toBeVisible();
  expect(within(discord).getByLabelText("Users who may approve")).toHaveAccessibleDescription(
    /Numeric Discord user IDs.*usernames, display names and tags do not work/,
  );
});

test("a_field_shows_the_hint_from_the_schema", async () => {
  renderSection("incidents");
  const field = await screen.findByLabelText("Failing runs before an incident opens");
  await waitFor(() =>
    expect(field).toHaveAccessibleDescription("Consecutive failing runs before an incident opens."),
  );
});

test("an_empty_field_shows_the_schema_default_as_its_placeholder", async () => {
  renderSection("incidents");
  const field = await screen.findByLabelText("Failing runs before an incident opens");
  await waitFor(() => expect(field).toHaveAttribute("placeholder", "2"));
});

test("model_provider_fields_are_mutually_exclusive", async () => {
  const user = userEvent.setup();
  renderSection("models");
  const models = await screen.findByRole("region", { name: "Models and triage" });
  await user.selectOptions(within(models).getByLabelText("Provider"), "openai_compatible");
  expect(within(models).getByLabelText("Base URL")).toBeVisible();
  expect(within(models).getByLabelText("Model")).toBeVisible();
  expect(within(models).queryByLabelText("CLI preset")).toBeNull();
  await user.selectOptions(within(models).getByLabelText("Provider"), "cli");
  expect(within(models).getByLabelText("CLI preset")).toBeVisible();
  expect(within(models).queryByLabelText("Base URL")).toBeNull();
  expect(within(models).queryByLabelText("Model")).toBeNull();
});

test("an_input_that_cannot_be_saved_says_what_is_expected_and_blocks_the_save", async () => {
  const user = userEvent.setup();
  renderSection("incidents");
  const field = await screen.findByLabelText("Failing runs before an incident opens");
  await user.clear(field);
  await user.type(field, "many");
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect(await screen.findAllByText(/Enter a number\./)).not.toHaveLength(0);
  expect(field).toHaveAttribute("aria-invalid", "true");
  expect(calls.filter((c) => c.route === "PATCH /api/v1/settings")).toHaveLength(0);
});

test("sensitive_save_prompts_for_password", async () => {
  const user = userEvent.setup();
  route("PATCH /api/v1/settings", (init) => {
    const body = init.body as { password?: string };
    return body.password === "right password!"
      ? { revision: 4, restarting: true }
      : failure(403, "forbidden", "wrong password");
  });
  renderSection("discord");
  const discord = await screen.findByRole("region", { name: "Discord" });
  await user.click(within(discord).getByRole("button", { name: "Replace Bot token" }));
  await user.type(within(discord).getByLabelText("Bot token"), "new-bot-token");
  await user.click(screen.getByRole("button", { name: "Save" }));
  const dialog = await screen.findByRole("dialog", { name: "Confirm with your password" });
  expect(calls.filter((c) => c.route === "PATCH /api/v1/settings")).toHaveLength(0);
  await user.type(within(dialog).getByLabelText("Password"), "wrong");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(await within(dialog).findByRole("alert")).toHaveTextContent("That password is not right.");
  await user.clear(within(dialog).getByLabelText("Password"));
  await user.type(within(dialog).getByLabelText("Password"), "right password!");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Back online")).toBeVisible();
  const last = calls.filter((c) => c.route === "PATCH /api/v1/settings").pop();
  expect(last?.init.body).toEqual({
    base_revision: 3,
    changes: { discord: { bot_token: { set: "new-bot-token" } } },
    password: "right password!",
  });
});

test("a_403_the_form_did_not_expect_opens_the_password_prompt", async () => {
  const user = userEvent.setup();
  route("PATCH /api/v1/settings", (init) => {
    const body = init.body as { password?: string };
    return body.password === "right password!"
      ? { revision: 4, restarting: true }
      : failure(403, "forbidden", "enter your password to make this change");
  });
  renderSection("incidents");
  const field = await screen.findByLabelText("Failing runs before an incident opens");
  await user.clear(field);
  await user.type(field, "5");
  await user.click(screen.getByRole("button", { name: "Save" }));
  const dialog = await screen.findByRole("dialog", { name: "Confirm with your password" });
  await user.type(within(dialog).getByLabelText("Password"), "right password!");
  await user.click(within(dialog).getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Back online")).toBeVisible();
});

test("fallback_model_section_tests_the_secondary_slot", async () => {
  const user = userEvent.setup();
  route("POST /api/v1/settings/test/llm", () => ({
    ok: false,
    message: "no fallback model is set up",
    latency_ms: 1,
  }));
  renderSection("fallback-model");
  const fallback = await screen.findByRole("region", { name: "Fallback model" });
  expect(within(fallback).getByText(/^Used when the main model fails/)).toBeVisible();
  await user.click(within(fallback).getByRole("button", { name: "Test the fallback model" }));
  const sent = calls.find((c) => c.route === "POST /api/v1/settings/test/llm");
  expect(sent?.init.body).toEqual({ changes: {}, slot: "secondary" });
  const failed = await within(fallback).findByText("The test failed");
  expect(failed).toBeVisible();
  expect(within(fallback).getByText("no fallback model is set up")).toBeVisible();
  expect(
    within(fallback).getByText(/Check the provider, the model name and the key/),
  ).toBeVisible();
});

test("testing_a_cli_model_asks_for_the_password_and_sends_it", async () => {
  const user = userEvent.setup();
  route("POST /api/v1/settings/test/llm", (init) => {
    const body = init.body as { password?: string };
    return body.password === "right password!"
      ? { ok: true, message: "answered", latency_ms: 5 }
      : failure(403, "forbidden", "enter your password to make this change");
  });
  renderSection("models");
  await user.click(await screen.findByRole("button", { name: "Test the model" }));
  const dialog = await screen.findByRole("dialog", { name: "Confirm with your password" });
  await user.type(within(dialog).getByLabelText("Password"), "wrong");
  await user.click(within(dialog).getByRole("button", { name: "Run the test" }));
  expect(await within(dialog).findByRole("alert")).toHaveTextContent("That password is not right.");
  await user.clear(within(dialog).getByLabelText("Password"));
  await user.type(within(dialog).getByLabelText("Password"), "right password!");
  await user.click(within(dialog).getByRole("button", { name: "Run the test" }));
  expect(await screen.findByText("The model answered")).toBeVisible();
  const last = calls.filter((c) => c.route === "POST /api/v1/settings/test/llm").pop();
  expect(last?.init.body).toMatchObject({ password: "right password!" });
});

test("a_working_connection_test_says_what_it_checked", async () => {
  const user = userEvent.setup();
  route("POST /api/v1/settings/test/discord", () => ({
    ok: true,
    message: "posted",
    latency_ms: 42,
  }));
  renderSection("discord");
  await user.click(await screen.findByRole("button", { name: "Send a test message" }));
  expect(await screen.findByText("Discord took a test message")).toBeVisible();
  expect(screen.getByText("posted (42 ms)")).toBeVisible();
});

test("adding_a_webhook_gives_it_fields_and_counts_nothing_until_one_is_set", async () => {
  const user = userEvent.setup();
  renderSection("webhooks");
  await user.type(await screen.findByLabelText("New webhook name"), "alerts");
  await user.click(screen.getByRole("button", { name: "Add webhook" }));
  expect(await screen.findByLabelText("alerts: kind")).toBeVisible();
  // A webhook with nothing set is not a change: the save bar stays away.
  expect(screen.queryByText(/unsaved change/)).toBeNull();
  expect(screen.queryByRole("button", { name: "Save" })).toBeNull();
});

test("the_updates_section_shows_versions_the_check_and_the_release_check_setting_together", async () => {
  renderSection("updates");
  const about = await screen.findByRole("region", { name: "About and updates" });
  expect(await within(about).findByRole("button", { name: "Check now" })).toBeVisible();
  expect(within(about).getAllByRole("button", { name: "Check now" })).toHaveLength(1);
  expect(within(about).getByRole("switch", { name: /Check for new releases/ })).toBeVisible();
  expect(await within(about).findByText("0.1.0")).toBeVisible();
  expect(await within(about).findByText("2 agents connected, 1 older than the hub.")).toBeVisible();
  expect(within(about).getByText("Update available")).toBeVisible();
});

test("an_unset_switch_shows_the_schema_default_and_toggling_it_off_is_a_change", async () => {
  const user = userEvent.setup();
  renderSection("updates");
  const about = await screen.findByRole("region", { name: "About and updates" });
  const check = within(about).getByRole("switch", { name: /Check for new releases/ });
  await waitFor(() => expect(check).toBeChecked());
  expect(within(about).getByText("default")).toBeVisible();

  await user.click(check);
  expect(screen.getByText(/1 unsaved change/)).toBeVisible();
  await user.click(check);
  expect(screen.queryByText(/unsaved change/), "back at the default is no change").toBeNull();
});
