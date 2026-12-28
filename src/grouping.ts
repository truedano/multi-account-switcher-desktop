export interface Account {
  id: string;
  displayName: string;
  startUrl: string | null;
  lastUrl: string | null;
  sortOrder: number;
  group: string | null;
  note: string | null;
  desktopUa: boolean;
}

export type AccountGroupingMode = "NONE" | "BY_GROUP" | "BY_SERVICE";

export interface AccountSection {
  key: string;
  label: string | null;
  accounts: Account[];
}

const ACCOUNT_PALETTE = [
  "#1D63DC", // blue
  "#15803D", // emerald
  "#4338CA", // indigo
  "#B45309", // amber
  "#BE123C", // rose
  "#0F766E", // teal
  "#6D28D9", // violet
  "#334155", // slate
];

export function accountBadgeColor(accountId: string): string {
  const num = Number.parseInt(accountId.replace(/^acc_/, ""), 10);
  if (!Number.isNaN(num) && num > 0) {
    return ACCOUNT_PALETTE[(num - 1) % ACCOUNT_PALETTE.length];
  }
  let hash = 0;
  for (let i = 0; i < accountId.length; i++) {
    hash = (hash * 31 + accountId.charCodeAt(i)) | 0;
  }
  return ACCOUNT_PALETTE[Math.abs(hash) % ACCOUNT_PALETTE.length];
}

export function compactUrlLabel(url: string | null, fallback = ""): string {
  const raw = (url ?? "").trim();
  if (!raw) return fallback;
  try {
    const parsed = new URL(raw);
    const host = parsed.hostname.replace(/^www\./i, "");
    const path = parsed.pathname && parsed.pathname !== "/" ? parsed.pathname : "";
    return path.length > 18 ? host : host + path;
  } catch {
    return raw;
  }
}

export function detectServiceLabel(rawUrl: string | null): string | null {
  const trimmed = (rawUrl ?? "").trim();
  if (!trimmed) return null;
  try {
    const host = new URL(trimmed).hostname
      .toLowerCase()
      .replace(/^www\./, "")
      .replace(/^m\./, "")
      .replace(/^mobile\./, "");
    if (!host) return null;
    if (host === "instagram.com" || host.endsWith(".instagram.com")) return "Instagram";
    if (
      host === "threads.net" ||
      host.endsWith(".threads.net") ||
      host === "threads.com" ||
      host.endsWith(".threads.com")
    ) {
      return "Threads";
    }
    if (
      host === "facebook.com" ||
      host.endsWith(".facebook.com") ||
      host === "fb.com" ||
      host.endsWith(".fb.com")
    ) {
      return "Facebook";
    }
    if (host === "youtube.com" || host.endsWith(".youtube.com") || host === "youtu.be") return "YouTube";
    if (host === "x.com" || host === "twitter.com" || host.endsWith(".twitter.com")) return "X";
    if (host === "tiktok.com" || host.endsWith(".tiktok.com")) return "TikTok";
    if (host === "chatgpt.com" || host === "chat.openai.com") return "ChatGPT";
    if (host === "claude.ai") return "Claude";
    if (host === "gemini.google.com") return "Gemini";
    if (host === "google.com" || host.endsWith(".google.com")) return "Google";
    return host;
  } catch {
    return null;
  }
}

export function filterAccounts(
  accounts: Account[],
  query: string,
  selectedGroup: string | null
): Account[] {
  const q = query.trim().toLowerCase();
  return accounts.filter((account) => {
    const groupMatch = !selectedGroup || (account.group ?? "").trim() === selectedGroup;
    if (!groupMatch) return false;
    if (!q) return true;
    return (
      account.displayName.toLowerCase().includes(q) ||
      (account.group ?? "").toLowerCase().includes(q) ||
      (account.startUrl ?? "").toLowerCase().includes(q) ||
      (account.lastUrl ?? "").toLowerCase().includes(q) ||
      (account.note ?? "").toLowerCase().includes(q)
    );
  });
}

export function buildSections(
  accounts: Account[],
  globalStartUrl: string | null,
  mode: AccountGroupingMode
): AccountSection[] {
  if (mode === "NONE") {
    return [{ key: "all", label: null, accounts }];
  }
  const map = new Map<string, AccountSection>();
  for (const account of accounts) {
    let label: string | null = null;
    if (mode === "BY_GROUP") {
      const g = (account.group ?? "").trim();
      label = g || null;
    } else {
      const effective =
        (account.startUrl && account.startUrl.trim()) ||
        (account.lastUrl && account.lastUrl.trim()) ||
        globalStartUrl;
      label = detectServiceLabel(effective);
    }
    const key = label ? `${mode}:${label}` : `${mode}:__none__`;
    const existing = map.get(key);
    if (existing) {
      existing.accounts.push(account);
    } else {
      map.set(key, { key, label, accounts: [account] });
    }
  }
  return Array.from(map.values()).sort((a, b) => {
    if ((a.label === null) !== (b.label === null)) {
      return a.label === null ? 1 : -1;
    }
    return (a.label ?? "").toLowerCase().localeCompare((b.label ?? "").toLowerCase());
  });
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(2)} MB`;
}
