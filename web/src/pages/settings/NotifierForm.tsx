/**
 * The form for a new outgoing notifier. A JSON webhook takes a name, the address it posts to,
 * how requests prove they come from this hub and the secret; a Matrix room takes a name, the
 * homeserver, the bot's access token and the room id. Both take the lowest severity they are sent
 * and how long a request may take. The address, the secret and the token are never shown again
 * once saved.
 */
import { useId, useState } from "react";
import { Select } from "../../ui/fields";
import { Button } from "../../ui/kit";
import { CopyButton } from "../../ui/CopyButton";
import type { Json } from "./model";
import styles from "./Settings.module.css";

const NAME = /^[a-z0-9_-]{1,64}$/;
const ROOM_ID = /^![^:\s]+:\S+$/;

/** What is wrong with a room id, or nothing when it is fine or still empty. */
function roomProblem(room: string): string | undefined {
  if (!room) return undefined;
  if (room.startsWith("#"))
    return "That is a room alias, and aliases do not work. Use the room id, which starts with !.";
  return ROOM_ID.test(room) ? undefined : "A room id looks like !abc123:example.org.";
}

function strongSecret(): string {
  const bytes = new Uint8Array(24);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The form. `onAdd` gets the name and the notifier as it goes into the settings. */
export function NotifierForm({
  taken,
  onAdd,
  onCancel,
}: {
  taken: readonly string[];
  onAdd: (name: string, notifier: Json) => void;
  onCancel: () => void;
}) {
  const id = useId();
  const [kind, setKind] = useState("webhook");
  const matrix = kind === "matrix";
  const [name, setName] = useState("");
  const [homeserver, setHomeserver] = useState("");
  const [token, setToken] = useState("");
  const [room, setRoom] = useState("");
  const [url, setUrl] = useState("");
  const [auth, setAuth] = useState("bearer");
  const [secret, setSecret] = useState("");
  const [severity, setSeverity] = useState("info");
  const [timeout, setTimeout] = useState("15s");
  const clean = name.trim().toLowerCase();
  const problem = !clean
    ? undefined
    : !NAME.test(clean)
      ? "Use lowercase letters, digits, - and _ (at most 64)."
      : taken.includes(clean)
        ? "A notifier already has this name."
        : undefined;
  const roomIssue = roomProblem(room.trim());
  const why = !clean
    ? "Name it first."
    : problem
      ? problem
      : matrix
        ? !/^https?:\/\/\S+$/.test(homeserver.trim())
          ? "Give the homeserver address."
          : !token
            ? "Set the access token."
            : !room.trim()
              ? "Give the room id."
              : roomIssue
        : !/^https?:\/\/\S+$/.test(url.trim())
          ? "Give the address it posts to."
          : auth !== "none" && !secret
            ? "Set its secret."
            : undefined;

  const add = () => {
    const n: Record<string, Json> = matrix
      ? {
          kind: "matrix",
          homeserver: homeserver.trim(),
          access_token: { set: token },
          room_id: room.trim(),
          enabled: true,
          timeout: timeout.trim() || "15s",
        }
      : {
          url: { set: url.trim() },
          auth,
          enabled: true,
          timeout: timeout.trim() || "15s",
        };
    if (!matrix && auth !== "none") n.secret = { set: secret };
    if (severity !== "info") n.min_severity = severity;
    onAdd(clean, n);
    setName("");
    setUrl("");
    setSecret("");
    setHomeserver("");
    setToken("");
    setRoom("");
  };

  const timeoutField = (
    <div className={styles.field}>
      <label htmlFor={`${id}-timeout`} className={styles.label}>
        Give up after
      </label>
      <input id={`${id}-timeout`} value={timeout} onChange={(e) => setTimeout(e.target.value)} />
    </div>
  );

  return (
    <form
      className={styles.addForm}
      onSubmit={(e) => {
        e.preventDefault();
        if (!why) add();
      }}
    >
      <div className={`${styles.wide} ${styles.kindRow}`}>
        <Select
          label="Kind"
          layout="form"
          value={kind}
          onChange={setKind}
          options={[
            { value: "webhook", label: "JSON webhook" },
            { value: "matrix", label: "Matrix" },
          ]}
        />
      </div>
      <div className={styles.field}>
        <label htmlFor={`${id}-name`} className={styles.label}>
          Name
        </label>
        <input
          id={`${id}-name`}
          value={name}
          placeholder="ntfy"
          aria-invalid={problem ? true : undefined}
          aria-describedby={`${id}-name-hint`}
          onChange={(e) => setName(e.target.value)}
        />
        <small id={`${id}-name-hint`} className={problem ? styles.problem : undefined}>
          {problem ?? "Only for you: it names this notifier in lists and the audit."}
        </small>
      </div>
      {!matrix && (
        <Select
          label="Proof"
          layout="form"
          value={auth}
          onChange={setAuth}
          options={[
            { value: "bearer", label: "Bearer token" },
            { value: "hmac", label: "Signed body (HMAC)" },
            { value: "none", label: "None" },
          ]}
        />
      )}
      <Select
        label="Send"
        layout="form"
        value={severity}
        onChange={setSeverity}
        options={[
          { value: "info", label: "Everything" },
          { value: "warning", label: "Warnings and up" },
          { value: "critical", label: "Critical only" },
        ]}
      />
      {matrix && timeoutField}
      {matrix ? (
        <>
          <div className={`${styles.field} ${styles.wide}`}>
            <label htmlFor={`${id}-homeserver`} className={styles.label}>
              Homeserver
            </label>
            <input
              id={`${id}-homeserver`}
              type="url"
              autoComplete="off"
              spellCheck={false}
              className={styles.mono}
              value={homeserver}
              placeholder="https://matrix.example.org"
              onChange={(e) => setHomeserver(e.target.value)}
            />
            <small>Where the bot account lives. Use https.</small>
          </div>
          <div className={`${styles.field} ${styles.wide}`}>
            <label htmlFor={`${id}-token`} className={styles.label}>
              Access token
            </label>
            <input
              id={`${id}-token`}
              type="password"
              autoComplete="off"
              spellCheck={false}
              className={styles.mono}
              value={token}
              onChange={(e) => setToken(e.target.value)}
            />
            <small>The bot account&apos;s token. Once saved, the hub never shows it again.</small>
          </div>
          <div className={`${styles.field} ${styles.wide}`}>
            <label htmlFor={`${id}-room`} className={styles.label}>
              Room id
            </label>
            <input
              id={`${id}-room`}
              autoComplete="off"
              spellCheck={false}
              className={styles.mono}
              value={room}
              placeholder="!abc123:matrix.example.org"
              aria-invalid={roomIssue ? true : undefined}
              aria-describedby={`${id}-room-hint`}
              onChange={(e) => setRoom(e.target.value)}
            />
            <small id={`${id}-room-hint`} className={roomIssue ? styles.problem : undefined}>
              {roomIssue ??
                "Looks like !id:server. Aliases such as #room:server do not work. In Element: Room settings, Advanced, Internal room ID. The bot must be in the room, and the room must not be encrypted."}
            </small>
          </div>
        </>
      ) : (
        <>
          <div className={`${styles.field} ${styles.wide}`}>
            <label htmlFor={`${id}-url`} className={styles.label}>
              Address
            </label>
            <input
              id={`${id}-url`}
              type="url"
              autoComplete="off"
              spellCheck={false}
              className={styles.mono}
              value={url}
              placeholder="https://ntfy.example/domovoi"
              onChange={(e) => setUrl(e.target.value)}
            />
            <small>It often holds a token, so it is never shown once saved.</small>
          </div>
        </>
      )}
      {!matrix && (
        <>
          {auth !== "none" && (
            <div className={`${styles.field} ${styles.wide}`}>
              <label htmlFor={`${id}-secret`} className={styles.label}>
                {auth === "hmac" ? "Signing key" : "Token"}
              </label>
              <span className={styles.inputRow}>
                <input
                  id={`${id}-secret`}
                  type="text"
                  autoComplete="off"
                  spellCheck={false}
                  className={styles.mono}
                  value={secret}
                  onChange={(e) => setSecret(e.target.value)}
                />
                <Button icon="key" onClick={() => setSecret(strongSecret())}>
                  Make one
                </Button>
                {secret && <CopyButton text={secret} />}
              </span>
              <small>
                Copy it into the other tool now: once saved, the hub never shows it again.
              </small>
            </div>
          )}
        </>
      )}
      {!matrix && timeoutField}
      <div className={`${styles.formActions} ${styles.wide}`}>
        <Button onClick={onCancel}>Not now</Button>
        <Button type="submit" icon="plus" disabledReason={why}>
          Add it to the changes
        </Button>
      </div>
    </form>
  );
}
