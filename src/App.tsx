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

// Éléments stables : chaque page visitée reste montée, avec son état.
const PAGES = {
  home: <HomePage />,
  clean: <CleanPage />,
  apps: <AppsPage />,
  storage: <StoragePage />,
  system: <SystemPage />,
  dev: <DevPage />,
  history: <HistoryPage />,
  settings: <SettingsPage />,
};

function Router() {
  const { settings } = useApp();
  return (
    <MotionConfig reducedMotion={settings.reduceMotion ? "always" : "user"}>
      <AppLayout pages={PAGES} />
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
