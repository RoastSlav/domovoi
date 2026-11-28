import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Invite } from "../../api/types";
import { EnrollCommand } from "./EnrollCommand";
import { addressFromBrowser } from "./hubAddress";

const WARNING = 'The command dials "domovoi", the hub\'s own name.';

function invite(overrides: Partial<Invite> = {}): Invite {
  return {
    host_id: "host-pi",
    token: "tok-1",
    expires_at: "2099-11-01T12:10:00Z",
    fingerprint: "AB:CD",
    command: "domovoi agent enroll --hub wss://domovoi:7421/ --token tok-1 --fingerprint AB:CD",
    warning: WARNING,
    ...overrides,
  };
}

test("enroll_command_defaults_the_hub_address_to_the_browsers_host_and_the_agent_port", () => {
  render(<EnrollCommand invite={invite()} browserHost="192.168.1.20" />);
  expect(screen.getByLabelText("Enrollment command")).toHaveTextContent(
    "--hub wss://192.168.1.20:7421/ --token tok-1",
  );
  expect(screen.getByLabelText("Hub address the agent dials")).toHaveValue(
    "wss://192.168.1.20:7421/",
  );
  expect(screen.getByRole("alert")).toHaveTextContent(WARNING);
});

test("enroll_command_follows_the_address_typed_into_the_input", async () => {
  const user = userEvent.setup();
  render(<EnrollCommand invite={invite()} browserHost="192.168.1.20" />);
  const input = screen.getByLabelText("Hub address the agent dials");
  await user.clear(input);
  await user.type(input, "wss://hub.lan:7421/");
  expect(screen.getByLabelText("Enrollment command")).toHaveTextContent(
    "--hub wss://hub.lan:7421/ --token tok-1",
  );
});

test("enroll_command_keeps_the_hubs_own_name_for_a_loopback_browser_and_still_offers_the_input", () => {
  render(<EnrollCommand invite={invite()} browserHost="localhost" />);
  expect(screen.getByLabelText("Enrollment command")).toHaveTextContent(
    "--hub wss://domovoi:7421/",
  );
  expect(screen.getByLabelText("Hub address the agent dials")).toHaveValue("wss://domovoi:7421/");
});

test("enroll_command_is_untouched_when_the_hub_raised_no_warning", () => {
  render(
    <EnrollCommand
      invite={invite({
        warning: null,
        command: "domovoi agent enroll --hub wss://hub.lan:7421/ --token t",
      })}
      browserHost="192.168.1.20"
    />,
  );
  expect(screen.getByLabelText("Enrollment command")).toHaveTextContent("wss://hub.lan:7421/");
  expect(screen.queryByLabelText("Hub address the agent dials")).toBeNull();
});

test("address_from_browser_brackets_an_ipv6_host", () => {
  expect(addressFromBrowser("wss://domovoi:7421/", "fd00::5")).toBe("wss://[fd00::5]:7421/");
});
