/** Sign in, or create the first account from the setup link. */
import { useState, type FormEvent } from "react";
import { useSession } from "../../api/session";
import { DomovoiMark } from "../../ui/Domovoi";
import { Button, Panel } from "../../ui/kit";
import { describeError } from "../../ui/states";
import styles from "./SignInPage.module.css";

/** The page shown to someone who is not signed in. */
export function SignInPage({ mode }: { mode: "login" | "setup" }) {
  const { login, setup } = useSession();
  const token = new URLSearchParams(window.location.search).get("token") ?? "";
  const [username, setUsername] = useState(mode === "setup" ? "admin" : "");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const missingToken = mode === "setup" && !token;

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      if (mode === "setup") {
        await setup(token, username, password);
        window.history.replaceState(null, "", "/");
      } else {
        await login(username, password);
      }
    } catch (failure) {
      setError(describeError(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className={styles.page}>
      <Panel as="section" className={styles.card} aria-labelledby="signin-title">
        <DomovoiMark size={52} />
        <h1 id="signin-title">{mode === "setup" ? "Set up Domovoi" : "Sign in to Domovoi"}</h1>
        <p className={styles.lead}>
          {mode === "setup"
            ? "Choose the account that approves everything Domovoi does."
            : "The house is watched. Sign in to see what needs you."}
        </p>
        <form onSubmit={submit} className={styles.form}>
          <label>
            Username
            <input
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              required
            />
          </label>
          <label>
            Password
            <input
              type="password"
              autoComplete={mode === "setup" ? "new-password" : "current-password"}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              required
            />
          </label>
          {error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )}
          <Button
            type="submit"
            variant="primary"
            disabled={busy}
            disabledReason={
              missingToken
                ? "Open the setup link the hub printed; it carries the token."
                : undefined
            }
          >
            {mode === "setup" ? "Create account" : "Sign in"}
          </Button>
        </form>
      </Panel>
    </main>
  );
}
