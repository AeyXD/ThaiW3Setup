import { useEffect, useState } from "react";
import { BookmarkPlus, Check, Trash2 } from "lucide-react";
import { Badge, Button, Input, Panel, type Tone } from "../design/primitives";
import { formatFontSummary } from "../lib/fontMix";
import { deleteProfile, listProfiles, saveProfile } from "../lib/ipc";
import type { InstallOptions, SettingsProfile } from "../lib/types";

interface Props {
  options: InstallOptions;
  onApplyProfile: (next: InstallOptions) => void;
  onNotify?: (message: string, tone?: Tone) => void;
  onRequestConfirm?: (state: {
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
    onConfirm: () => void;
  }) => void;
}

export function ProfilesScreen({
  options,
  onApplyProfile,
  onNotify,
  onRequestConfirm,
}: Props) {
  const [profiles, setProfiles] = useState<SettingsProfile[]>([]);
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [appliedId, setAppliedId] = useState<string | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    listProfiles().then(setProfiles).catch(() => {});
  }, []);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    setError("");
    setSaving(true);
    const savedName = name.trim();
    try {
      const updated = await saveProfile(null, savedName, options);
      setProfiles(updated);
      setName("");
      onNotify?.(`บันทึกโปรไฟล์ "${savedName}" แล้ว`, "ok");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleApply = (p: SettingsProfile) => {
    onApplyProfile({
      ...p.options,
      mix_fonts: p.options.mix_fonts ?? false,
      font_dialog: p.options.font_dialog ?? "",
      font_title: p.options.font_title ?? "",
      font_book: p.options.font_book ?? "",
      game_path: options.game_path || p.options.game_path,
    });
    setAppliedId(p.id);
    onNotify?.(`โหลดการตั้งค่าจากโปรไฟล์ "${p.name}" แล้ว`, "ok");
    window.setTimeout(() => setAppliedId(null), 1800);
  };

  const handleDelete = (p: SettingsProfile) => {
    const performDelete = async () => {
      const updated = await deleteProfile(p.id);
      setProfiles(updated);
      onNotify?.(`ลบโปรไฟล์ "${p.name}" แล้ว`, "neutral");
    };
    if (onRequestConfirm) {
      onRequestConfirm({
        title: "ยืนยันการลบโปรไฟล์",
        confirmLabel: "ลบโปรไฟล์",
        danger: true,
        message: `ต้องการลบโปรไฟล์ "${p.name}" หรือไม่?`,
        onConfirm: () => void performDelete(),
      });
    } else {
      void performDelete();
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-5">
      <Panel
        title="บันทึกค่าที่ตั้งไว้เป็นโปรไฟล์ใหม่"
        subtitle="เก็บชุดการตั้งค่าฟอนต์ รูปแบบซับ สี ตำแหน่ง HUD และชีตคำแปลเสริม เพื่อสลับใช้งานได้ทันที"
      >
        <form onSubmit={handleSave} className="flex flex-wrap items-end gap-3">
          <div className="min-w-[240px] flex-1">
            <Input
              label="ชื่อโปรไฟล์"
              placeholder="เช่น เล่นบน Steam Deck, อัดวิดีโอซับใหญ่, ไทยล้วน"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          <Button type="submit" variant="secondary" disabled={saving || !name.trim()}>
            <BookmarkPlus className="h-4 w-4" strokeWidth={1.5} />
            บันทึกโปรไฟล์จากค่าปัจจุบัน
          </Button>
        </form>
        {error && <p className="mt-2.5 mb-0 text-xs text-[var(--status-bad)]">{error}</p>}
      </Panel>

      <Panel title="โปรไฟล์ที่บันทึกไว้">
        {profiles.length === 0 ? (
          <div className="py-8 text-center text-helper text-[var(--ink-muted)]">
            ยังไม่มีโปรไฟล์ที่บันทึกไว้
          </div>
        ) : (
          <div className="divide-y divide-[var(--border-subtle)]">
            {profiles.map((p) => {
              const dt = p.updated_at
                ? new Date(p.updated_at * 1000).toLocaleDateString("th-TH")
                : "-";
              return (
                <div
                  key={p.id}
                  className="flex flex-wrap items-center justify-between gap-3 py-3"
                >
                  <div className="min-w-0">
                    <div className="text-sm font-medium text-[var(--ink-primary)]">
                      {p.name}
                    </div>
                    <div className="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-[var(--ink-muted)]">
                      <Badge>{formatFontSummary(p.options)}</Badge>
                      <Badge>{p.options.mode === "double" ? "ซับสองภาษา" : "ไทยล้วน"}</Badge>
                      <Badge>ขนาด {p.options.size1}px</Badge>
                      <span>อัปเดต: {dt}</span>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <Button size="sm" variant="secondary" onClick={() => handleApply(p)}>
                      {appliedId === p.id ? (
                        <>
                          <Check className="tw-pop-in h-4 w-4 text-[var(--status-ok)]" strokeWidth={1.5} />
                          นำมาใช้แล้ว
                        </>
                      ) : (
                        "โหลดค่านี้"
                      )}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      title="ลบโปรไฟล์"
                      aria-label="ลบโปรไฟล์"
                      onClick={() => handleDelete(p)}
                    >
                      <Trash2 className="h-4 w-4 text-[var(--status-bad)]" strokeWidth={1.5} />
                    </Button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </Panel>
    </div>
  );
}
