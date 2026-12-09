import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ProgressWindow } from "./components/ProgressWindow";
import "./styles/m3.css";
import { applyTheme, readStoredTheme } from "./lib/theme";
import { installNativeGuards } from "./lib/nativeGuards";

installNativeGuards();

document.documentElement.classList.add("pw-html");
document.body.classList.add("pw-body");
applyTheme(readStoredTheme());
window.addEventListener("storage", () => applyTheme(readStoredTheme()));

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ProgressWindow />
  </StrictMode>,
);
