/** The address after `--hub` in an enroll command, or undefined when there is none. */
export function hubUrlOf(command: string): string | undefined {
  return /--hub\s+(\S+)/.exec(command)?.[1];
}

/** True for a browser host name that only the browser's own machine can reach. */
export function isLoopbackHost(host: string): boolean {
  const bare = host.replace(/^\[|\]$/g, "");
  return bare === "localhost" || bare === "::1" || bare.startsWith("127.") || bare === "";
}

/**
 * The hub address the agent could dial if it is on the same host the browser used: the
 * address in `url` with its host replaced by `browserHost`, so the agent port stays. Nothing
 * when the browser reached the hub over loopback, which says nothing about other machines.
 */
export function addressFromBrowser(url: string, browserHost: string): string | undefined {
  if (isLoopbackHost(browserHost)) {
    return undefined;
  }
  try {
    const parsed = new URL(url);
    const v6 = browserHost.includes(":") && !browserHost.startsWith("[");
    const host = v6 ? `[${browserHost}]` : browserHost;
    return `${parsed.protocol}//${host}${parsed.port ? `:${parsed.port}` : ""}/`;
  } catch {
    return undefined;
  }
}

/** `command` with the address after `--hub` replaced by `url`. */
export function withHubUrl(command: string, url: string): string {
  return command.replace(/(--hub\s+)\S+/, (_, flag: string) => `${flag}${url}`);
}
