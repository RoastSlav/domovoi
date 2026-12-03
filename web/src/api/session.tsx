/** Who is signed in. Loads the session once and keeps the CSRF token for the client. */
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { ApiError, api, setCsrfToken, unwrap, type Schemas } from "./client";

type SessionState =
  | { status: "loading" }
  | { status: "signed-out" }
  | { status: "signed-in"; session: Schemas["SessionDto"] }
  | { status: "error"; error: Error };

type SessionContextValue = {
  state: SessionState;
  /** Signs in with a username and password. Throws an `ApiError` on failure. */
  login: (username: string, password: string) => Promise<void>;
  /** Creates the first account from the setup link's token. */
  setup: (token: string, username: string, password: string) => Promise<void>;
  logout: () => Promise<void>;
};

const SessionContext = createContext<SessionContextValue | null>(null);

/** Provides the session to the app. */
export function SessionProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<SessionState>({ status: "loading" });

  const accept = useCallback((session: Schemas["SessionDto"]) => {
    setCsrfToken(session.csrf_token);
    setState({ status: "signed-in", session });
  }, []);

  useEffect(() => {
    unwrap(api.GET("/api/v1/session"))
      .then(accept)
      .catch((error: unknown) => {
        if (error instanceof ApiError && error.status === 401) {
          setState({ status: "signed-out" });
        } else {
          setState({ status: "error", error: error as Error });
        }
      });
  }, [accept]);

  const value = useMemo<SessionContextValue>(
    () => ({
      state,
      login: async (username, password) =>
        accept(await unwrap(api.POST("/api/v1/auth/login", { body: { username, password } }))),
      setup: async (token, username, password) =>
        accept(
          await unwrap(api.POST("/api/v1/auth/setup", { body: { token, username, password } })),
        ),
      logout: async () => {
        await unwrap(api.POST("/api/v1/auth/logout"));
        setCsrfToken(null);
        setState({ status: "signed-out" });
      },
    }),
    [state, accept],
  );

  return <SessionContext.Provider value={value}>{children}</SessionContext.Provider>;
}

/** The current session and the sign-in actions. */
export function useSession(): SessionContextValue {
  const value = useContext(SessionContext);
  if (!value) {
    throw new Error("useSession outside SessionProvider");
  }
  return value;
}
