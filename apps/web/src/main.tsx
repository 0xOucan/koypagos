import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app";
import { loadServer } from "./lib/account";
import { native } from "./lib/pos";
import { loadSettings } from "./lib/settings";
import "./styles.css";

await Promise.all([loadServer(), loadSettings()]);
createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
// The APK already ships its files; only the website needs an offline cache.
if (!native && import.meta.env.PROD && "serviceWorker" in navigator) void navigator.serviceWorker.register("/sw.js");
