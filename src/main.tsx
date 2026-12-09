import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { OverlayView } from "./components/OverlayView";
import "./index.css";

const isOverlay = new URLSearchParams(window.location.search).get("view") === "overlay";

if (isOverlay) {
  document.documentElement.classList.add("overlay-mode");
  document.body.classList.add("overlay-mode");
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isOverlay ? <OverlayView /> : <App />}
  </React.StrictMode>
);
