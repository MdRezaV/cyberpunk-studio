/**
 * The entry point of the studio.
 */

import React from "react";
import ReactDOM from "react-dom/client";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import App from "./App";
import "./index.css";

const container = document.getElementById("root");
if (!container) throw new Error("The root element is missing");

ReactDOM.createRoot(container).render(
  <React.StrictMode>
    <TooltipProvider delayDuration={250}>
      <App />
      <Toaster theme="dark" position="bottom-right" richColors closeButton />
    </TooltipProvider>
  </React.StrictMode>,
);
