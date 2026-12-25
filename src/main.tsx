import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { useStore } from "./store";

/** Loads the settings (interface language) before the first render, then mounts the app. */
async function bootstrap() {
  await useStore.getState().loadSettings();
  const root = document.getElementById("root");
  if (root) {
    ReactDOM.createRoot(root).render(
      <React.StrictMode>
        <App />
      </React.StrictMode>,
    );
  }
}

void bootstrap();
