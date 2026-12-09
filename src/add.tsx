import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/m3.css";
import "./styles/add.css";
import { AddWindow } from "./components/AddWindow";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AddWindow />
  </StrictMode>,
);
