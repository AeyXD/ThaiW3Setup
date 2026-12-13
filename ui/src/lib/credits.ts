/*
 * รายชื่อผู้มีส่วนร่วมและเครดิตสำหรับหน้าต่าง "เกี่ยวกับ ThaiW3Setup" และเครดิตท้ายเกม
 *
 * วิธีเพิ่มเครดิตในอนาคต:
 * - เพิ่มผู้มีส่วนร่วม หมวดใหม่ หรือฟอนต์: แก้ไขใน `crates/thaiw3-core/data/credits.json` (`sections` / `fonts`)
 *   (ข้อมูลที่แก้จะถูกนำไปแสดงทั้งในหน้าต่างเกี่ยวกับและในเครดิตท้ายเกมหลังติดตั้ง/อัปเดต)
 * - เพิ่มทรัพยากร/ขอบคุณพิเศษ: เติมรายการใน `RESOURCE_CREDITS` (ใส่ลิงก์ได้ด้วย `{ label, url }`)
 */

import creditsData from "../../../crates/thaiw3-core/data/credits.json";

export interface CreditMember {
  name: string;
  role?: string;
}

export interface CreditSection {
  id: string;
  title: string;
  subtitle: string;
  members: CreditMember[];
}

export interface FontCredit {
  name: string;
  credit: string;
}

export type CreditTextPart = string | { label: string; url: string };

export interface ResourceCredit {
  id: string;
  label: string;
  parts: CreditTextPart[];
}

export const CREDIT_SECTIONS: CreditSection[] = creditsData.sections;

export const FONT_CREDITS: FontCredit[] = creditsData.fonts;

export const RESOURCE_CREDITS: ResourceCredit[] = [
  {
    id: "dual-sub",
    label: "patch ซับสองภาษาต้นฉบับ",
    parts: ["svvv"],
  },
  {
    id: "hud-bg",
    label: "ภาพพื้นหลังในหน้าต่างปรับตำแหน่งซับ",
    parts: [
      "MILOGAME_AVIF HDR (",
      {
        label: "อัลบั้ม Zonerama",
        url: "https://eu.zonerama.com/PrestigiousCap4934/Album/16612460",
      },
      ")",
    ],
  },
  {
    id: "word-wrap-dict",
    label: "พจนานุกรมตัดคำ (65,758 คำ)",
    parts: [
      "union ของ ",
      {
        label: "pythainlp corpus",
        url: "https://github.com/PyThaiNLP/pythainlp",
      },
      " (Apache License 2.0) และ ICU thaidict (Unicode License) — รวมผ่าน ",
      {
        label: "thaiwrap",
        url: "https://github.com/AeyXD/thaiwrap",
      },
    ],
  },
  {
    id: "icons",
    label: "ไอคอนปุ่ม",
    parts: [
      {
        label: "Material Symbols",
        url: "https://github.com/google/material-design-icons",
      },
      " ของ Google (Apache License 2.0) สร้างด้วย devtools/make_ui_icons.py",
    ],
  },
];

export const LEGAL_NOTICE =
  "The Witcher 3: Wild Hunt © CD PROJEKT S.A. โปรแกรมนี้เป็นผลงานของแฟนเกม ไม่เกี่ยวข้องกับ CD PROJEKT RED";
