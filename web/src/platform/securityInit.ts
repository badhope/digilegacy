import type { SecurityStatus } from "./types";
import { WRITE_TOKEN_KEY } from "./bootstrapToken";

const USE_MOCK = import.meta.env.VITE_USE_MOCK === "true";
const API_BASE = import.meta.env.VITE_API_BASE ?? "";

export interface SecurityInitData extends SecurityStatus {
  recoveryCode: string;
}

export interface SecurityInitReply {
  success: boolean;
  code: string;
  message: string;
  data?: SecurityInitData;
}

const MOCK_REPLY: SecurityInitReply = {
  success: true,
  code: "OK",
  message: "mock",
  data: {
    configured: true,
    locked: false,
    recoveryConfigured: true,
    keySource: "passphrase",
    lastBackupAt: "",
    recoveryCode: "DEMO-RECOVERY-CODE",
  },
};

function writeToken(): string {
  if (typeof window === "undefined") return "";
  return window.sessionStorage.getItem(WRITE_TOKEN_KEY) ?? "";
}

export async function initVault(password: string): Promise<SecurityInitReply> {
  if (USE_MOCK) return MOCK_REPLY;
  try {
    const headers: Record<string, string> = { "Content-Type": "application/json" };
    const token = writeToken();
    if (token) headers.Authorization = `Bearer ${token}`;
    const response = await fetch(`${API_BASE}/api/v1/security/init`, {
      method: "POST",
      headers,
      body: JSON.stringify({ password }),
    });
    return (await response.json()) as SecurityInitReply;
  } catch {
    return { success: false, code: "NETWORK", message: "本地 API 不可达" };
  }
}