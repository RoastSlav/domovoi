/** Routes: sign-in and setup outside the shell, every other page inside it. */
import { Navigate, Route, Routes, useLocation } from "react-router";
import { LiveProvider } from "./api/events";
import { useSession } from "./api/session";
import { AttentionPage } from "./pages/attention/AttentionPage";
import { HomePage } from "./pages/home/HomePage";
import { IncidentPage } from "./pages/incidents/IncidentPage";
import { IncidentsPage } from "./pages/incidents/IncidentsPage";
import { AddHostPage } from "./pages/hosts/AddHostPage";
import { FirstScanReview } from "./pages/hosts/FirstScanReview";
import { HostPage } from "./pages/hosts/HostPage";
import { HostsPage } from "./pages/hosts/HostsPage";
import { OperationPage } from "./pages/operations/OperationPage";
import { OperationsPage } from "./pages/operations/OperationsPage";
import { KnowledgePage } from "./pages/knowledge/KnowledgePage";
import { NotePage } from "./pages/knowledge/NotePage";
import { InstallPage } from "./pages/packages/InstallPage";
import { JobPage } from "./pages/packages/JobPage";
import { PackagePage } from "./pages/packages/PackagePage";
import { PackagesPage } from "./pages/packages/PackagesPage";
import { PolicyPage } from "./pages/policy/PolicyPage";
import { AuditPage } from "./pages/audit/AuditPage";
import { SettingsPage } from "./pages/settings/SettingsPage";
import { PublishPage } from "./pages/policy/PublishPage";
import { OperatorPage } from "./pages/operator/OperatorPage";
import { Placeholder } from "./pages/Placeholder";
import { SearchPage } from "./pages/search/SearchPage";
import { SignInPage } from "./pages/signin/SignInPage";
import { AppShell } from "./shell/AppShell";
import { LoadError, Loading } from "./ui/states";

function SignedIn() {
  return (
    <LiveProvider>
      <AppShell />
    </LiveProvider>
  );
}

/** The whole app. */
export function App() {
  const { state } = useSession();
  const location = useLocation();

  if (state.status === "loading") {
    return <Loading label="Opening Domovoi" />;
  }
  if (state.status === "error") {
    return <LoadError error={state.error} onRetry={() => window.location.reload()} />;
  }
  if (state.status === "signed-out") {
    const setup = location.pathname === "/setup";
    return <SignInPage mode={setup ? "setup" : "login"} />;
  }

  return (
    <Routes>
      <Route element={<SignedIn />}>
        <Route index element={<HomePage />} />
        <Route path="attention" element={<AttentionPage />} />
        <Route path="incidents" element={<IncidentsPage />} />
        <Route path="incidents/:id" element={<IncidentPage />} />
        {/* One route, so opening or leaving a conversation keeps the page (and its list) mounted. */}
        <Route path="operator/:id?" element={<OperatorPage />} />
        <Route path="operations" element={<OperationsPage />} />
        <Route path="operations/:id" element={<OperationPage />} />
        <Route path="hosts" element={<HostsPage />} />
        <Route path="hosts/new" element={<AddHostPage />} />
        <Route path="hosts/:name" element={<HostPage />} />
        <Route path="hosts/:name/review" element={<FirstScanReview />} />
        <Route path="packages" element={<PackagesPage />} />
        <Route path="packages/jobs/:id" element={<JobPage />} />
        <Route path="packages/:name/:version" element={<PackagePage />} />
        <Route path="packages/:name/:version/install" element={<InstallPage kind="install" />} />
        <Route
          path="packages/:name/:version/uninstall"
          element={<InstallPage kind="uninstall" />}
        />
        <Route path="knowledge" element={<KnowledgePage />} />
        <Route path="knowledge/notes/:id" element={<NotePage />} />
        <Route path="policy" element={<PolicyPage />} />
        <Route path="policy/publish" element={<PublishPage />} />
        <Route path="audit" element={<AuditPage />} />
        {/* One route, so changing group keeps the page and its unsaved changes mounted. */}
        <Route path="settings/:group?" element={<SettingsPage />} />
        <Route path="search" element={<SearchPage />} />
        <Route path="setup" element={<Navigate to="/" replace />} />
        <Route path="*" element={<Placeholder title="Not found" />} />
      </Route>
    </Routes>
  );
}
