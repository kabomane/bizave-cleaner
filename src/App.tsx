import { MotionConfig } from "motion/react";
import { AppLayout } from "./layouts/AppLayout";
import { AppProvider, useApp } from "./lib/store";
import { AppsPage } from "./pages/Apps";
import { CleanPage, DevPage } from "./pages/Clean";
import { HistoryPage } from "./pages/History";
import { HomePage } from "./pages/Home";
import { SettingsPage } from "./pages/Settings";
import { StoragePage } from "./pages/Storage";
import { SystemPage } from "./pages/System";

function Router() {
  const { page, settings } = useApp();
  const view = {
    home: <HomePage />,
    clean: <CleanPage />,
    apps: <AppsPage />,
    storage: <StoragePage />,
    system: <SystemPage />,
    dev: <DevPage />,
    history: <HistoryPage />,
    settings: <SettingsPage />,
  }[page];
  return (
    <MotionConfig reducedMotion={settings.reduceMotion ? "always" : "user"}>
      <AppLayout>{view}</AppLayout>
    </MotionConfig>
  );
}

export default function App() {
  return (
    <AppProvider>
      <Router />
    </AppProvider>
  );
}
