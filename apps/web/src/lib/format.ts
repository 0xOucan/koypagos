const mxn = new Intl.NumberFormat("es-MX", { style: "currency", currency: "MXN" });
const day = new Intl.DateTimeFormat("es-MX", { weekday: "short", day: "numeric", month: "short" });
const time = new Intl.DateTimeFormat("es-MX", { hour: "numeric", minute: "2-digit" });

/** Display only. All arithmetic stays in integer centavos. */
export const money = (centavos: number) => mxn.format(centavos / 100);
export const date = (s: number) => day.format(s * 1000);
export const clock = (s: number) => time.format(s * 1000);
export const now = () => Math.floor(Date.now() / 1000);
export const uid = (prefix: string) => `${prefix}_${crypto.randomUUID().replaceAll("-", "")}`;

/** Parses a decimal typed by a person into an integer, without floats. */
function scaled(text: string, decimals: number): number | null {
  const m = /^(\d{0,9})(?:[.,](\d*))?$/.exec(text.replace(/[$\s]/g, ""));
  if (!m || (!m[1] && !m[2])) return null;
  const frac = m[2] ?? "";
  if (frac.length > decimals) return null;
  return Number((m[1] || "0") + frac.padEnd(decimals, "0"));
}
export const parseMoney = (text: string) => scaled(text, 2);
export const parseQuantity = (text: string) => scaled(text, 3);
export const plain = (value: number, decimals: number) => {
  const s = String(Math.abs(value)).padStart(decimals + 1, "0");
  const frac = s.slice(-decimals).replace(/0+$/, "");
  return `${value < 0 ? "-" : ""}${s.slice(0, -decimals)}${frac ? `.${frac}` : ""}`;
};
export const plainMoney = (c: number) => (c % 100 ? `${Math.floor(c / 100)}.${String(c % 100).padStart(2, "0")}` : String(c / 100));
export const quantity = (milli: number, unit: string) => `${plain(milli, 3)} ${unit}`;

/** Half-up, same rule as koy-pos::line_total. BigInt avoids precision loss. */
export const lineTotal = (price: number, milli: number) => Number((BigInt(price) * BigInt(milli) + 500n) / 1000n);
export const startOfDay = (offset = 0) => { const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() + offset); return Math.floor(d.getTime() / 1000); };
