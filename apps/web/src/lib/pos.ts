import { invoke, isTauri } from "@tauri-apps/api/core";
import { webPos } from "./pos-web";

export interface Product { id: string; name: string; barcode: string | null; priceCentavos: number; unit: "pza" | "kg" | "l"; stockMilli: number; favorite: boolean }
export interface SaleItem { productId: string | null; name: string; unitPriceCentavos: number; quantityMilli: number; lineCentavos: number }
export interface NewSale { id: string; items: SaleItem[]; method: "cash" | "codi"; cashReceivedCentavos: number | null; demo: boolean; now: number }
export interface Sale { id: string; createdAt: number; completedAt: number | null; totalCentavos: number; method: "cash" | "codi"; status: "PENDING" | "COMPLETED" | "CANCELLED"; cashReceivedCentavos: number | null; paymentId: string | null; demo: boolean; items: SaleItem[] }
export interface CashSession { id: string; openedAt: number; closedAt: number | null; openingCentavos: number; countedCentavos: number | null; expectedCentavos: number }

/** Local store. SQLite through Rust on Android, IndexedDB on the web. Same rules, same tests. */
export interface Pos {
  products(): Promise<Product[]>;
  saveProduct(p: Product, now: number): Promise<void>;
  archiveProduct(id: string): Promise<void>;
  createSale(s: NewSale): Promise<Sale>;
  attachPayment(saleId: string, paymentId: string, demo: boolean): Promise<void>;
  /** Returns false when the sale was already completed. */
  completeCodi(paymentId: string, now: number): Promise<boolean>;
  cancelSale(saleId: string): Promise<void>;
  sale(id: string): Promise<Sale | null>;
  sales(from: number, to: number): Promise<Sale[]>;
  unsettled(since: number): Promise<Sale[]>;
  openSession(id: string, opening: number, now: number): Promise<CashSession>;
  currentSession(): Promise<CashSession | null>;
  closeSession(counted: number, now: number): Promise<CashSession>;
  setting(key: string): Promise<string | null>;
  setSetting(key: string, value: string): Promise<void>;
  /** Account master secret, wrapped by Android Keystore or a non-extractable WebCrypto key. */
  readSecret(): Promise<string | null>;
  writeSecret(value: string): Promise<void>;
}

export const native = isTauri();

const tauriPos: Pos = {
  products: () => invoke("products"),
  saveProduct: (product, now) => invoke("save_product", { product, now }),
  archiveProduct: (id) => invoke("archive_product", { id }),
  createSale: (sale) => invoke("create_sale", { sale }),
  attachPayment: (saleId, paymentId, demo) => invoke("attach_payment", { saleId, paymentId, demo }),
  completeCodi: (paymentId, now) => invoke("complete_codi", { paymentId, now }),
  cancelSale: (saleId) => invoke("cancel_sale", { saleId }),
  sale: (id) => invoke("get_sale", { id }),
  sales: (from, to) => invoke("sales", { from, to }),
  unsettled: (since) => invoke("unsettled", { since }),
  openSession: (id, opening, now) => invoke("open_session", { id, opening, now }),
  currentSession: () => invoke("current_session"),
  closeSession: (counted, now) => invoke("close_session", { counted, now }),
  setting: (key) => invoke("setting", { key }),
  setSetting: (key, value) => invoke("set_setting", { key, value }),
  readSecret: () => invoke("read_secret"),
  writeSecret: (value) => invoke("write_secret", { value }),
};

export const pos: Pos = native ? tauriPos : webPos;
