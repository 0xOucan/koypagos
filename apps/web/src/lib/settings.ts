import { create } from "zustand";
import { pos } from "./pos";

export interface Settings { theme: "system" | "light" | "dark"; contrast: boolean; large: boolean; feedback: boolean; shop: string }
const defaults: Settings = { theme: "system", contrast: false, large: false, feedback: true, shop: "" };

interface State extends Settings { set(change: Partial<Settings>): void }
export const useSettings = create<State>()((set, get) => ({
  ...defaults,
  set: (change) => {
    set(change);
    apply();
    const { set: _, ...values } = get();
    void pos.setSetting("ui", JSON.stringify(values));
  },
}));
const dark = matchMedia("(prefers-color-scheme: dark)");
function apply() {
  const s = useSettings.getState();
  const d = document.documentElement.dataset;
  d.theme = s.theme === "system" ? (dark.matches ? "dark" : "light") : s.theme;
  d.contrast = s.contrast ? "high" : "normal";
  d.text = s.large ? "large" : "normal";
}
dark.addEventListener("change", apply);
export async function loadSettings() {
  try { useSettings.setState({ ...defaults, ...JSON.parse((await pos.setting("ui")) ?? "{}") }); } catch { /* keep defaults */ }
  apply();
}

/** Success is always visible as text too; sound and vibration are extras. */
export function celebrate() {
  if (!useSettings.getState().feedback) return;
  navigator.vibrate?.([80, 60, 160]);
  try {
    const ctx = new AudioContext();
    [660, 990].forEach((hz, i) => {
      const [o, g] = [ctx.createOscillator(), ctx.createGain()];
      const t = ctx.currentTime + i * 0.14;
      o.frequency.value = hz;
      g.gain.setValueAtTime(0.2, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.3);
      o.connect(g).connect(ctx.destination);
      o.start(t);
      o.stop(t + 0.3);
    });
    setTimeout(() => void ctx.close(), 1000);
  } catch { /* no audio device */ }
}
