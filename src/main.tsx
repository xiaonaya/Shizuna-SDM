import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles/m3.css";
import "./styles/errors.css";
import "./styles/editors.css";
import "./styles/achievement.css";
import "goey-toast/styles.css";
import { applyTheme, readStoredTheme } from "./lib/theme";
import { installNativeGuards } from "./lib/nativeGuards";

applyTheme(readStoredTheme());
installNativeGuards();

// （成就弹窗调试期间用于强制整页刷新，验证完保留注释即可）

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
