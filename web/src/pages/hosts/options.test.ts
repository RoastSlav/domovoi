import { describe, expect, it } from "vitest";
import { hostIconInfo } from "../../ui/hostIcons";
import { everyHost, hostOption, namedHostOption } from "./options";
import { host } from "./testing";

describe("host choices", () => {
  it("draws each host with its machine icon, the owner's choice or the hub's guess", () => {
    expect(hostOption(host("nas", { icon: "nas" }))).toEqual({
      value: "nas",
      label: "nas",
      icon: "hostNas",
    });
    expect(hostOption(host("pi", { icon: "board" }), "id-pi").value).toBe("id-pi");
  });

  it("draws every host as the whole fleet, and a host the list lacks as a plain server", () => {
    expect(everyHost("").icon).toBe("hosts");
    expect(namedHostOption("gone", [])).toEqual({
      value: "gone",
      label: "gone",
      icon: "hostTower",
    });
  });

  it("falls back to a server for an icon this page does not know", () => {
    expect(hostIconInfo("toaster")).toEqual(hostIconInfo("server"));
  });
});
