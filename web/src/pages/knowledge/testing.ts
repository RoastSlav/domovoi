/** Test data for the knowledge area. */
import type { Schemas } from "../../api/client";
import type { Names } from "./words";

export { mockApi, renderAt } from "../incidents/testing";
export { host } from "../hosts/testing";

const now = new Date().toISOString();

/** Host ids to names, as the pages build them from the host list. */
export const names: Names = {
  hosts: new Map([
    ["id-nas", "nas"],
    ["id-pi", "pi"],
  ]),
  entities: new Map([["ent-b2", "B2 home-hub"]]),
  icons: new Map([
    ["id-nas", "hostNas"],
    ["id-pi", "hostBoard"],
  ]),
};

/** The owner's current fact about nas. */
export function fact(over: Partial<Schemas["KnowledgeFactDto"]> = {}): Schemas["KnowledgeFactDto"] {
  return {
    id: "f-1",
    actor: "dev",
    content_purged: false,
    created_at: now,
    observed_at: now,
    predicate: "role",
    source: "user",
    status: "current",
    stored_status: "current",
    subject: "host:id-nas",
    value: "file server",
    version: 1,
    ...over,
  };
}

/** A link between two subjects. */
export function relation(over: Partial<Schemas["RelationDto"]> = {}): Schemas["RelationDto"] {
  return {
    id: "r-1",
    actor: "dev",
    content_purged: false,
    created_at: now,
    observed_at: now,
    from: "host:id-pi",
    to: "host:id-nas",
    kind: "depends_on",
    source: "user",
    status: "current",
    stored_status: "current",
    version: 1,
    ...over,
  };
}

/** A global note. */
export function note(over: Partial<Schemas["NoteDto"]> = {}): Schemas["NoteDto"] {
  return {
    id: "n-1",
    title: "Who to call",
    body_markdown: "1. Me\n2. The ISP",
    host_id: null,
    tags: ["contacts"],
    updated_at: now,
    ...over,
  };
}
