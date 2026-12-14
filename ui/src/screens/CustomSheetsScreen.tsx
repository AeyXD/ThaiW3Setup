import { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  ChevronRight,
  ExternalLink,
  Plus,
  RefreshCw,
  RotateCcw,
  Tags,
  Trash2,
} from "lucide-react";
import { Badge, Banner, Button, Input, Panel, Select, type Tone } from "../design/primitives";
import { addCustomSheet, listCustomSheetsStats, openExternalUrl } from "../lib/ipc";
import { isCommunityNameTab } from "../lib/optionsDiff";
import {
  NAME_GROUP_KEY,
  appendCustomSheet,
  buildPriorityRows,
  isDefaultPriorityOrder,
  movePriorityRow,
  resetPriorityOrder,
  sheetKey,
} from "../lib/sheetOrder";
import type { CustomSheetConfig, InstallOptions, SheetStats } from "../lib/types";

const INLINE_NAME_TABS = new Set(["ชื่อตัวละคร", "ชื่อเมือง", "ชื่อมอนสเตอร์"]);

interface Props {
  options: InstallOptions;
  onUpdateOptions: (patch: Partial<InstallOptions>) => void;
  onNotify?: (message: string, tone?: Tone) => void;
  onRequestConfirm?: (state: {
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
    onConfirm: () => void;
  }) => void;
}

export function CustomSheetsScreen({
  options,
  onUpdateOptions,
  onNotify,
  onRequestConfirm,
}: Props) {
  const [stats, setStats] = useState<Record<string, SheetStats>>({});
  const [urlInput, setUrlInput] = useState("");
  const [nameInput, setNameInput] = useState("");
  const [tabInput, setTabInput] = useState("");
  const [adding, setAdding] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [recentlyMovedKey, setRecentlyMovedKey] = useState<string | null>(null);
  const [statsFlashTick, setStatsFlashTick] = useState(0);
  const [error, setError] = useState("");
  const [refreshTick, setRefreshTick] = useState(0);

  const keyOf = sheetKey;

  useEffect(() => {
    let alive = true;
    const isManualRefresh = refreshTick > 0;
    if (isManualRefresh) setRefreshing(true);
    listCustomSheetsStats(options.custom_sheets)
      .then((list) => {
        if (!alive) return;
        const map: Record<string, SheetStats> = {};
        for (const item of list) {
          const k = item.tab ? `${item.sheetId}#${item.tab}` : item.sheetId;
          map[k] = item;
        }
        setStats(map);
        if (isManualRefresh) {
          setStatsFlashTick((n) => n + 1);
          onNotify?.("อัปเดตสถิติคำแปลเสริมแล้ว", "ok");
        }
      })
      .catch(() => {
        if (alive && isManualRefresh) {
          onNotify?.("โหลดสถิติไม่สำเร็จ กรุณาลองใหม่", "warn");
        }
      })
      .finally(() => {
        if (alive) setRefreshing(false);
      });
    return () => {
      alive = false;
    };
  }, [options.custom_sheets, refreshTick]); // eslint-disable-line react-hooks/exhaustive-deps

  const sheets = options.custom_sheets;
  const nameSheets = useMemo(() => sheets.filter(isCommunityNameTab), [sheets]);
  const priorityRows = useMemo(() => buildPriorityRows(sheets), [sheets]);
  const nameGroupIdx = useMemo(
    () => priorityRows.findIndex((r) => r.kind === "name_group"),
    [priorityRows],
  );
  const isDefaultOrder = useMemo(() => isDefaultPriorityOrder(sheets), [sheets]);

  const allNamesEnabled = nameSheets.length > 0 && nameSheets.every((s) => s.enabled);
  const allNamesThaiOnly =
    nameSheets.length > 0 && nameSheets.every((s) => s.name_mode === "thai");
  const allNamesDouble =
    nameSheets.length > 0 && nameSheets.every((s) => s.name_mode !== "thai");

  const updateSheetAt = (target: CustomSheetConfig, patch: Partial<CustomSheetConfig>) => {
    const tk = keyOf(target);
    onUpdateOptions({
      custom_sheets: sheets.map((s) => (keyOf(s) === tk ? { ...s, ...patch } : s)),
    });
  };

  const moveRow = (rowKey: string, delta: -1 | 1) => {
    const next = movePriorityRow(sheets, rowKey, delta);
    if (next === sheets) return;
    onUpdateOptions({ custom_sheets: next });
    setRecentlyMovedKey(rowKey);
    window.setTimeout(() => setRecentlyMovedKey((cur) => (cur === rowKey ? null : cur)), 550);
  };

  const handleResetOrder = () => {
    if (isDefaultOrder) return;
    onUpdateOptions({ custom_sheets: resetPriorityOrder(sheets) });
    onNotify?.("คืนค่าลำดับคำแปลเสริมเป็นค่าเริ่มต้นแล้ว", "neutral");
  };

  const removeSheet = (target: CustomSheetConfig) => {
    const tk = keyOf(target);
    const label = target.name || target.sheet_id;
    const performRemove = () => {
      onUpdateOptions({ custom_sheets: sheets.filter((s) => keyOf(s) !== tk) });
      onNotify?.(`ลบชีต "${label}" ออกจากรายการแล้ว`, "neutral");
    };
    if (onRequestConfirm) {
      onRequestConfirm({
        title: "ยืนยันการลบชีตคำแปลเสริม",
        confirmLabel: "ลบออกจากรายการ",
        danger: true,
        message: `ต้องการลบ "${label}" ออกจากชุดคำแปลเสริมหรือไม่?`,
        onConfirm: performRemove,
      });
    } else {
      performRemove();
    }
  };

  const setAllNameModes = (mode: "thai" | "double") => {
    onUpdateOptions({
      custom_sheets: sheets.map((s) => (isCommunityNameTab(s) ? { ...s, name_mode: mode } : s)),
    });
  };

  const setAllNamesEnabled = (enabled: boolean) => {
    onUpdateOptions({
      custom_sheets: sheets.map((s) => (isCommunityNameTab(s) ? { ...s, enabled } : s)),
    });
  };

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    setAdding(true);
    try {
      const created = await addCustomSheet(urlInput, nameInput, tabInput);
      const exists = sheets.some((s) => keyOf(s) === keyOf(created));
      if (exists) {
        setError("มีชีตนี้อยู่ในรายการแล้ว");
      } else {
        onUpdateOptions({ custom_sheets: appendCustomSheet(sheets, created) });
        setUrlInput("");
        setNameInput("");
        setTabInput("");
        onNotify?.(`เพิ่มชีต "${created.name || created.sheet_id}" แล้ว`, "ok");
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setAdding(false);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5">
      <Banner tone="neutral" title="ลำดับความสำคัญของคำแปลเสริม">
        หากหลายชีตมีข้อความ ID เดียวกัน ชีตที่อยู่ <strong>ด้านล่าง</strong> จะทับค่าของชีตที่อยู่ด้านบน
      </Banner>

      {nameSheets.length > 0 && (
        <Panel
          title="ชื่อเฉพาะจากชุมชน (ตัวละคร เมือง เควส สกิล มอนสเตอร์ ไอเทม เกวนต์)"
          subtitle="หมวดที่ปิดไว้จะไม่ทับคำแปลของชีตเสริมที่เปิดอยู่ และจะคงภาษาอังกฤษเฉพาะส่วนที่มาจากคำแปลหลัก"
          actions={
            <div className="flex flex-wrap items-center gap-2">
              <Button
                size="sm"
                variant="secondary"
                onClick={() => setAllNamesEnabled(!allNamesEnabled)}
              >
                {allNamesEnabled ? "ปิดทั้งหมด" : "เปิดทั้งหมด"}
              </Button>
              <div className="inline-flex rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] p-0.5 text-xs">
                <button
                  type="button"
                  onClick={() => setAllNameModes("double")}
                  className={`rounded-[var(--radius-tag)] px-2.5 py-1 transition-colors cursor-pointer ${
                    allNamesDouble
                      ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)]"
                      : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  ทุกหมวด: 2 ภาษา
                </button>
                <button
                  type="button"
                  onClick={() => setAllNameModes("thai")}
                  className={`rounded-[var(--radius-tag)] px-2.5 py-1 transition-colors cursor-pointer ${
                    allNamesThaiOnly
                      ? "bg-[var(--surface-elevated)] font-medium text-[var(--ink-primary)]"
                      : "text-[var(--ink-secondary)] hover:text-[var(--ink-primary)]"
                  }`}
                >
                  ไทยล้วน
                </button>
              </div>
            </div>
          }
        >
          <div className="mb-3 flex items-start justify-between gap-3 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-sunken)] px-3.5 py-2.5">
            <label className="flex items-start gap-2.5 cursor-pointer min-w-0">
              <input
                type="checkbox"
                checked={options.inline_names}
                onChange={(e) => onUpdateOptions({ inline_names: e.target.checked })}
                className="mt-0.5 h-4 w-4 accent-[var(--accent-primary)]"
              />
              <div className="min-w-0">
                <div className="text-sm font-medium text-[var(--ink-primary)]">
                  แปลชื่อในประโยคด้วย
                </div>
                <div className="text-xs text-[var(--ink-muted)]">
                  แทนชื่อตัวละคร, ชื่อเมือง และชื่อมอนสเตอร์ที่ติ๊กเปิดไว้ เป็นภาษาไทยล้วนในบทสนทนาและข้อความในเกม (แม้เลือกโหมด 2 ภาษา)
                </div>
              </div>
            </label>
          </div>
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            {nameSheets.map((s) => {
              const st = stats[keyOf(s)];
              const mode = s.name_mode === "thai" ? "thai" : "double";
              const showInlineBadge =
                options.inline_names && s.enabled && INLINE_NAME_TABS.has(s.tab);
              return (
                <div
                  key={keyOf(s)}
                  className="flex items-center justify-between gap-2.5 rounded-[var(--radius-control)] border border-[var(--border-subtle)] bg-[var(--surface-elevated)] px-3 py-2.5"
                >
                  <label className="flex items-center gap-2.5 cursor-pointer min-w-0">
                    <input
                      type="checkbox"
                      checked={s.enabled}
                      onChange={(e) => updateSheetAt(s, { enabled: e.target.checked })}
                      className="h-4 w-4 accent-[var(--accent-primary)]"
                    />
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5 min-w-0">
                        <span className="truncate text-sm font-medium text-[var(--ink-primary)]">
                          {s.tab || s.name}
                        </span>
                        {showInlineBadge && (
                          <span className="shrink-0">
                            <Badge tone="ok">ในประโยค</Badge>
                          </span>
                        )}
                      </div>
                      <div className="font-mono text-xs text-[var(--ink-muted)] tabular-nums">
                        {st?.count != null ? `${st.count.toLocaleString()} คำ` : "-"}
                        {st?.percent != null ? ` · ${(st.percent * 100).toFixed(0)}%` : ""}
                      </div>
                    </div>
                  </label>
                  {s.enabled && (
                    <div className="w-28 shrink-0">
                      <Select
                        aria-label={`รูปแบบภาษา ${s.tab || s.name}`}
                        value={mode}
                        onChange={(e) => updateSheetAt(s, { name_mode: e.target.value })}
                      >
                        <option value="double">2 ภาษา</option>
                        <option value="thai">ไทย</option>
                      </Select>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </Panel>
      )}

      <Panel
        title="ชุดคำแปลเสริมตามลำดับ"
        subtitle="เปิด/ปิด หรือเลื่อนลำดับความสำคัญบน-ล่างได้ตามต้องการ"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="ghost"
              disabled={isDefaultOrder}
              onClick={handleResetOrder}
            >
              <RotateCcw className="h-4 w-4" strokeWidth={1.5} />
              คืนค่าลำดับเริ่มต้น
            </Button>
            <Button
              size="sm"
              variant="secondary"
              disabled={refreshing}
              onClick={() => setRefreshTick((t) => t + 1)}
            >
              <RefreshCw
                className={`h-4 w-4 ${refreshing ? "animate-spin" : ""}`}
                strokeWidth={1.5}
              />
              {refreshing ? "กำลังโหลด..." : "รีเฟรชสถิติ"}
            </Button>
          </div>
        }
      >
        <div className="divide-y divide-[var(--border-subtle)]">
          {priorityRows.map((row, idx) => {
            const isFirst = idx === 0;
            const isLast = idx === priorityRows.length - 1;
            const isMoved = recentlyMovedKey === row.key;

            if (row.kind === "name_group") {
              const enabledCount = row.sheets.filter((ns) => ns.enabled).length;
              return (
                <div
                  key={row.key}
                  className={`flex flex-wrap items-center justify-between gap-3 py-3 px-2.5 -mx-2.5 rounded-[var(--radius-control)] bg-[var(--surface-sunken)]/70 transition-colors duration-[var(--motion-fast)] ${
                    isMoved ? "tw-pulse-once" : ""
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0 flex-1">
                    <Tags
                      className="h-4 w-4 shrink-0 text-[var(--accent-primary)]"
                      strokeWidth={1.5}
                    />
                    <div className="min-w-0">
                      <div className="truncate text-sm font-medium text-[var(--ink-primary)]">
                        ชื่อเฉพาะจากชุมชน
                      </div>
                      <div className="truncate text-xs text-[var(--ink-muted)]">
                        ตั้งค่าหมวดและโหมดภาษาจากกล่องด้านบน · ชีตที่อยู่ด้านล่างแถวนี้จะทับชื่อเฉพาะได้
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <Badge tone={enabledCount > 0 ? "ok" : "neutral"}>
                      เปิด {enabledCount}/{row.sheets.length} หมวด
                    </Badge>
                    <Button
                      size="sm"
                      variant="ghost"
                      title="เลื่อนขึ้น"
                      aria-label="เลื่อนขึ้น"
                      disabled={isFirst}
                      onClick={() => moveRow(NAME_GROUP_KEY, -1)}
                    >
                      <ArrowUp className="h-4 w-4" strokeWidth={1.5} />
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      title="เลื่อนลง"
                      aria-label="เลื่อนลง"
                      disabled={isLast}
                      onClick={() => moveRow(NAME_GROUP_KEY, 1)}
                    >
                      <ArrowDown className="h-4 w-4" strokeWidth={1.5} />
                    </Button>
                  </div>
                </div>
              );
            }

            const s = row.sheet;
            const k = row.key;
            const st = stats[k];
            const sheetUrl = `https://docs.google.com/spreadsheets/d/${s.sheet_id}`;
            const overridesNames = nameGroupIdx >= 0 && idx > nameGroupIdx;
            return (
              <div
                key={k}
                className={`flex flex-wrap items-center justify-between gap-3 py-3 rounded-[var(--radius-control)] transition-colors duration-[var(--motion-fast)] ${
                  isMoved ? "tw-pulse-once px-2 -mx-2" : ""
                }`}
              >
                <label className="flex items-center gap-3 min-w-0 flex-1 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={s.enabled}
                    onChange={(e) => updateSheetAt(s, { enabled: e.target.checked })}
                    className="h-4 w-4 accent-[var(--accent-primary)]"
                  />
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5 min-w-0">
                      <span className="truncate text-sm font-medium text-[var(--ink-primary)]">
                        {s.name || s.sheet_id}
                      </span>
                      {overridesNames && (
                        <span className="shrink-0">
                          <Badge tone={s.enabled ? "accent" : "neutral"}>ทับชื่อเฉพาะ</Badge>
                        </span>
                      )}
                    </div>
                    <div className="truncate font-mono text-xs text-[var(--ink-muted)]">
                      {s.sheet_id.slice(0, 14)}…{s.tab ? ` #${s.tab}` : ""}
                    </div>
                  </div>
                </label>

                <div className="flex items-center gap-1.5">
                  <span
                    key={`${k}-${statsFlashTick}`}
                    className={statsFlashTick > 0 ? "tw-pulse-once rounded-[var(--radius-tag)]" : ""}
                  >
                    <Badge tone={s.enabled ? "ok" : "neutral"}>
                      {st?.count != null ? `${st.count.toLocaleString()} คำ` : "-"}
                    </Badge>
                  </span>
                  <Button
                    size="sm"
                    variant="ghost"
                    title="เลื่อนขึ้น"
                    aria-label="เลื่อนขึ้น"
                    disabled={isFirst}
                    onClick={() => moveRow(k, -1)}
                  >
                    <ArrowUp className="h-4 w-4" strokeWidth={1.5} />
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    title="เลื่อนลง"
                    aria-label="เลื่อนลง"
                    disabled={isLast}
                    onClick={() => moveRow(k, 1)}
                  >
                    <ArrowDown className="h-4 w-4" strokeWidth={1.5} />
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    title="เปิดในเบราว์เซอร์"
                    aria-label="เปิดในเบราว์เซอร์"
                    onClick={() => void openExternalUrl(sheetUrl)}
                  >
                    <ExternalLink className="h-4 w-4" strokeWidth={1.5} />
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    title="ลบออก"
                    aria-label="ลบออก"
                    onClick={() => removeSheet(s)}
                  >
                    <Trash2 className="h-4 w-4 text-[var(--status-bad)]" strokeWidth={1.5} />
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      </Panel>

      <details className="tw-details rounded-[var(--radius-panel)] border border-[var(--border-subtle)] bg-[var(--surface-panel)] [box-shadow:var(--highlight-top)]">
        <summary className="flex items-center justify-between gap-3 px-5 py-4 text-sm font-medium text-[var(--ink-primary)] hover:bg-[var(--surface-elevated)]/60 rounded-[var(--radius-panel)]">
          <span className="inline-flex items-center gap-2">
            <ChevronRight className="tw-details-chevron h-4 w-4 text-[var(--ink-muted)]" strokeWidth={1.5} />
            <Plus className="h-4 w-4 text-[var(--accent-primary)]" strokeWidth={1.5} />
            เพิ่มชีตคำแปลจาก Google Sheets ของคุณ
          </span>
          <span className="text-xs font-normal text-[var(--ink-muted)]">สำหรับผู้แปลหรือปรับแก้เอง</span>
        </summary>
        <div className="border-t border-[var(--border-subtle)] p-5">
          <form onSubmit={handleAdd} className="grid grid-cols-1 gap-3 sm:grid-cols-12 items-end">
            <div className="sm:col-span-5">
              <Input
                label="ลิงก์หรือ Sheet ID"
                placeholder="https://docs.google.com/spreadsheets/d/..."
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                required
              />
            </div>
            <div className="sm:col-span-3">
              <Input
                label="ชื่อเรียก (ไม่ใส่จะดึงจากชีต)"
                placeholder="เช่น แปลเควสเสริม"
                value={nameInput}
                onChange={(e) => setNameInput(e.target.value)}
              />
            </div>
            <div className="sm:col-span-2">
              <Input
                label="ชื่อ Tab (ถ้ามี)"
                placeholder="Sheet1"
                value={tabInput}
                onChange={(e) => setTabInput(e.target.value)}
              />
            </div>
            <div className="sm:col-span-2">
              <Button type="submit" variant="secondary" disabled={adding || !urlInput.trim()} className="w-full">
                <Plus className="h-4 w-4" strokeWidth={1.5} />
                {adding ? "กำลังโหลด..." : "เพิ่มชีต"}
              </Button>
            </div>
          </form>
          {error && <p className="mt-2.5 mb-0 text-xs text-[var(--status-bad)]">{error}</p>}
        </div>
      </details>
    </div>
  );
}
