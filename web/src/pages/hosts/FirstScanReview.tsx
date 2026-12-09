/** The address digests and first-scan messages link to: a host's first-scan findings. */
import { Navigate, useParams } from "react-router";

/** Where a host's undecided first-scan findings are listed. */
export function firstScanFindingsPath(host: string): string {
  const query = new URLSearchParams({ host, scan: "first" });
  return `/incidents?${query.toString()}`;
}

/** Sends `/hosts/:name/review` to the incident list of the host's first-scan findings. */
export function FirstScanReview() {
  const { name = "" } = useParams();
  return <Navigate to={firstScanFindingsPath(name)} replace />;
}
