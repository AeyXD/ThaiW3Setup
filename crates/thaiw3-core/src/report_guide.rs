//! Guided problem categories, anti-vague validation, quick-fix auto-checks, and attachment helpers.

use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::GenericImageView;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::compat::OK;
use crate::game_detect::{identify, is_xbox_build, EDITION_UNKNOWN, EDITION_XBOX_UNSUPPORTED};
use crate::installer::{
    foreign_thai_mods, legacy_mods, renamed_our_mods, status as install_status, OUR_MODS,
};
use crate::compat::patch_mod_names;
use crate::mods_settings::{documents_dir, settings_paths};
use crate::options::SLOT_TR;
use crate::osutil::WINDOWS;

pub const MIN_NOTE_CHARS: usize = 20;
pub const MIN_UNIQUE_CHARS: usize = 6;
pub const MIN_CONCRETE_CHARS: usize = 8;

pub const MAX_ATTACHMENTS: usize = 5;
pub const MAX_ATTACHMENTS_TOTAL_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_IMAGE_DIM: u32 = 1920;
pub const COMPRESS_THRESHOLD: usize = 500 * 1024;

pub const USER_SETTINGS_FILES: &[&str] = &["dx12user.settings", "user.settings"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub key: &'static str,
    pub label: &'static str,
    pub choices: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: &'static str,
    pub label: &'static str,
    pub note_prompt: &'static str,
    pub example: &'static str,
    pub questions: Vec<Question>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationResult {
    pub ok: bool,
    pub field: String,
    pub message: String,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickFixHint {
    pub code: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub content_type: String,
    #[serde(with = "serde_bytes_base64_or_skip")]
    pub data: Vec<u8>,
    pub is_image: bool,
}

mod serde_bytes_base64_or_skip {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        Vec::<u8>::deserialize(d)
    }
}

impl Attachment {
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

pub fn categories() -> Vec<Category> {
    vec![
        Category {
            id: "install",
            label: "ติดตั้งหรืออัปเดตไม่ได้",
            note_prompt: "เล่าเพิ่มอีกนิดว่ากดทำอะไรไปบ้าง และหน้าจอขึ้นข้อความว่าอะไร",
            example: "ตัวอย่างที่ดี: กดปุ่มติดตั้งแล้วแถบวิ่งไปถึงประมาณครึ่งทาง จากนั้นขึ้นกล่องแจ้งเตือนว่าเปิดไฟล์ไม่ได้ (ถ้าแนบรูปหน้าจอตอนขึ้นแจ้งเตือนมาด้วยจะช่วยได้มาก)",
            questions: vec![
                Question {
                    key: "symptom",
                    label: "อาการที่เจอคือข้อไหน?",
                    choices: vec![
                        "กดติดตั้งแล้วขึ้นกล่องแจ้งเตือนว่าผิดพลาด",
                        "แถบดาวน์โหลดหรือติดตั้งค้างอยู่กับที่ไม่ขยับ",
                        "โปรแกรมหาโฟลเดอร์เกมไม่เจอ",
                        "เปิดโปรแกรมติดตั้งไม่ได้ หรือเปิดแล้วปิดเอง",
                        "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
                    ],
                },
                Question {
                    key: "launch_from",
                    label: "เปิดโปรแกรมนี้จากที่ไหน?",
                    choices: vec![
                        "แตกไฟล์ออกมาเป็นโฟลเดอร์แล้วค่อยเปิด",
                        "กดเปิดตรง ๆ จากในไฟล์ซิป (ยังไม่ได้แตกไฟล์)",
                        "ไม่แน่ใจ",
                    ],
                },
            ],
        },
        Category {
            id: "no_thai",
            label: "ติดตั้งแล้ว แต่ในเกมยังไม่เป็นภาษาไทย",
            note_prompt: "เล่าเพิ่มอีกนิดว่าเข้าเกมแล้วเห็นภาษาอะไรตรงไหนบ้าง และลองทำอะไรไปแล้วบ้าง",
            example: "ตัวอย่างที่ดี: กดติดตั้งเสร็จแล้ว เข้าเกมไปที่ตั้งค่าภาษาและเลือกคำว่า \"ไทย\" แล้ว แต่พอโหลดเซฟเข้ามา เมนูยังเป็นอังกฤษและซับบทพูดก็ไม่เปลี่ยนเป็นไทย",
            questions: vec![
                Question {
                    key: "what_shows",
                    label: "ตอนนี้ในเกมแสดงเป็นภาษาอะไรอยู่?",
                    choices: vec![
                        "เป็นภาษาอังกฤษทั้งหมด (ทั้งเมนูและซับบทพูด)",
                        "เมนูเป็นภาษาไทย แต่ซับบทพูดยังเป็นภาษาอังกฤษ",
                        "ซับบทพูดเป็นภาษาไทย แต่เมนูยังเป็นภาษาอังกฤษ",
                        "เป็นภาษาตุรกี หรือภาษาอื่นที่ไม่ใช่ไทย",
                    ],
                },
                Question {
                    key: "game_lang_set",
                    label: "เข้าไปเปลี่ยนภาษาในเมนูตั้งค่าของเกมเป็น \"ไทย\" แล้วหรือยัง?",
                    choices: vec![
                        "เปลี่ยนเป็น \"ไทย\" ในเกมแล้ว",
                        "หาคำว่า \"ไทย\" ในเมนูตั้งค่าของเกมไม่เจอ",
                        "ยังไม่ได้เข้าไปเปลี่ยนภาษาในเกม",
                        "เลือกติดตั้งแบบแทนภาษาอังกฤษ (สำหรับเกมจาก Xbox)",
                    ],
                },
                Question {
                    key: "store",
                    label: "ซื้อหรือเปิดเกมจากช่องทางไหน?",
                    choices: vec![
                        "Steam",
                        "GOG",
                        "Epic Games",
                        "Xbox / Microsoft Store",
                        "Mac (CrossOver / Whisky / อื่น ๆ)",
                        "อื่น ๆ",
                    ],
                },
            ],
        },
        Category {
            id: "font_sub",
            label: "ตัวอักษรเพี้ยน / สระลอย / ซับล้นหรือบังจอ",
            note_prompt: "อธิบายอาการที่เห็นบนหน้าจอ เช่น ตัวอักษรเป็นแบบไหน และเกิดตอนทำอะไรอยู่",
            example: "ตัวอย่างที่ดี: ตอนคุยกับตัวละครในฉากสนทนา ซับบรรทัดล่างซ้อนทับกับกล่องเลือกคำตอบ ใช้ฟอนต์ Sarabun ขนาด 32 (แนบรูปหน้าจอในเกมมาด้วยจะช่วยแก้ได้เร็วมาก)",
            questions: vec![
                Question {
                    key: "where",
                    label: "เจออาการนี้ตรงส่วนไหนของเกม?",
                    choices: vec![
                        "ซับระหว่างเล่น (ตอนเดินหรือต่อสู้)",
                        "ซับในฉากสนทนา หรือกล่องเลือกคำตอบ",
                        "หน้าเมนู / ชื่อของ / แผนที่ / สมุดบันทึก",
                        "วิดีโอคัตซีนเล่าเรื่อง",
                        "เป็นเกือบทุกส่วนในเกม",
                    ],
                },
                Question {
                    key: "kind",
                    label: "ลักษณะอาการที่เจอคือแบบไหน?",
                    choices: vec![
                        "ตัวอักษรขึ้นเป็นสี่เหลี่ยม หรืออ่านไม่ออก",
                        "สระลอย วรรณยุกต์ซ้อนกัน หรือวรรณยุกต์หาย",
                        "ตัวหนังสือใหญ่หรือเล็กเกินไป / ตกขอบจอ",
                        "ข้อความซ้อนทับกัน หรือตำแหน่งเลื่อนผิดที่",
                        "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
                    ],
                },
            ],
        },
        Category {
            id: "crash",
            label: "เกมเด้ง / ค้าง / เข้าเกมไม่ได้หลังลงภาษาไทย",
            note_prompt: "เล่าว่าเด้งตอนจังหวะไหน และมีหน้าต่างแจ้งเตือนข้อความอะไรขึ้นมาบ้าง",
            example: "ตัวอย่างที่ดี: กดเริ่มเกมผ่าน Steam แล้วขึ้นหน้าต่างแจ้งเตือนสีแดงพร้อมข้อความยาว ๆ ก่อนเข้าหน้าเมนูหลัก พอลองกดถอนภาษาไทยออกเกมเข้าได้ตามปกติ (แคปรูปหน้าต่างนั้นแนบมาได้เลย)",
            questions: vec![
                Question {
                    key: "when",
                    label: "เกมเด้งหรือค้างตอนจังหวะไหน?",
                    choices: vec![
                        "กดเริ่มเกมแล้วขึ้นหน้าต่างแจ้งเตือนผิดพลาดก่อนเข้าเกม",
                        "เข้าหน้าเมนูหลักได้ แต่เด้งหรือค้างตอนโหลดเซฟ",
                        "เล่นอยู่ดี ๆ แล้วเด้งหรือค้างระหว่างเล่น",
                        "กดเริ่มเกมแล้วเงียบไปเลย ไม่เปิดขึ้นมา",
                    ],
                },
                Question {
                    key: "after_uninstall",
                    label: "ถ้าลองกด \"ถอนการติดตั้ง\" ภาษาไทยออก เกมกลับมาเข้าได้ไหม?",
                    choices: vec![
                        "ถอนออกแล้วเข้าเกมได้ตามปกติ",
                        "ถอนออกแล้วก็ยังเข้าไม่ได้เหมือนเดิม",
                        "ยังไม่ได้ลองถอนออก",
                    ],
                },
            ],
        },
        Category {
            id: "translation",
            label: "คำแปลผิด / แปลแปลก / ยังไม่แปลบางจุด",
            note_prompt: "ระบุชื่อเควส ชื่อตัวละคร หรือข้อความที่เจอ เพื่อให้ทีมงานหาตำแหน่งแก้ไขได้ตรงจุด",
            example: "ตัวอย่างที่ดี: ในเควส [ชื่อเควส] ตอนคุยกับ [ชื่อตัวละคร] มีประโยคว่า \"...\" ซึ่งยังเป็นภาษาอังกฤษ หรือแปลความหมายคลาดเคลื่อน (แนบรูปหน้าจอตอนเจอข้อความมาได้เลย)",
            questions: vec![
                Question {
                    key: "area",
                    label: "เจอข้อความนี้ตรงส่วนไหนของเกม?",
                    choices: vec![
                        "บทพูดในฉากสนทนา หรือระหว่างเดินเล่น",
                        "ชื่อเควส หรือคำอธิบายเควส",
                        "ชื่อของ / สกิล / มอนสเตอร์ / การ์ดเกวนต์",
                        "หน้าเมนู หรือคำอธิบายระบบเกม",
                        "วิดีโอคัตซีนเล่าเรื่อง",
                    ],
                },
                Question {
                    key: "issue",
                    label: "ลักษณะปัญหาของคำแปลคือแบบไหน?",
                    choices: vec![
                        "ยังขึ้นเป็นภาษาอังกฤษอยู่ (ยังไม่แปล)",
                        "แปลความหมายผิด หรือไม่ตรงกับบริบท",
                        "พิมพ์ผิด / คำตกหล่น / มีสัญลักษณ์แปลก ๆ ปนอยู่",
                    ],
                },
            ],
        },
        Category {
            id: "other_mod",
            label: "มีปัญหากับม็อดอื่นที่ลงไว้",
            note_prompt: "ระบุชื่อม็อดอื่นที่ลงไว้ร่วมกัน และอาการที่เกิดขึ้นตอนเข้าเกม",
            example: "ตัวอย่างที่ดี: ลงม็อด Ink and Iron ผ่าน Mod Manager และเปิดแพตช์ใช้ร่วมแล้ว แต่พอเปิดหน้ากระเป๋าเก็บของยังมีบางคำขึ้นเป็นสี่เหลี่ยม",
            questions: vec![
                Question {
                    key: "mod_method",
                    label: "ลงม็อดอื่นเพิ่มเติมด้วยวิธีไหน?",
                    choices: vec![
                        "วางไฟล์ลงโฟลเดอร์ mods เอง",
                        "ใช้โปรแกรมช่วยจัดการม็อด (Mod Manager / Vortex)",
                        "ใช้ Steam Workshop",
                        "ไม่แน่ใจ",
                    ],
                },
                Question {
                    key: "mod_symptom",
                    label: "อาการที่เกิดขึ้นเมื่อใช้ร่วมกันคืออะไร?",
                    choices: vec![
                        "เมนูหรือหน้าต่างของม็อดอื่นไม่เป็นภาษาไทย / ขึ้นสี่เหลี่ยม",
                        "เปิดเกมไม่ได้ ขึ้นหน้าต่างแจ้งเตือนก่อนเข้าเกม",
                        "ภาษาไทยหายหรือกลับมาเป็นภาษาอังกฤษ",
                        "อาการอื่น (อธิบายเพิ่มด้านล่าง)",
                    ],
                },
            ],
        },
        Category {
            id: "other",
            label: "ปัญหาอื่น ๆ",
            note_prompt: "อธิบายรายละเอียดว่ากำลังทำอะไรอยู่ เกิดอะไรขึ้น และอยากให้ช่วยเรื่องอะไร",
            example: "ตัวอย่างที่ดี: เล่าขั้นตอนที่ทำ อาการที่เกิดขึ้นจริง และผลที่คาดหวังไว้ให้ชัดเจน",
            questions: vec![Question {
                key: "scope",
                label: "เรื่องนี้เกิดขึ้นที่ไหน?",
                choices: vec![
                    "เกิดขึ้นในตัวโปรแกรมติดตั้งภาษาไทย",
                    "เกิดขึ้นตอนเปิดหรือเล่นเกม",
                    "ข้อเสนอแนะ หรือเรื่องอื่น ๆ",
                ],
            }],
        },
    ]
}

pub fn get_category(category_id: &str) -> Option<Category> {
    categories().into_iter().find(|c| c.id == category_id)
}

static FILLER_WORDS_SORTED: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut words = vec![
        "ช่วยดูให้หน่อย",
        "ช่วยแก้ให้หน่อย",
        "ช่วยแก้หน่อย",
        "ช่วยเช็คให้หน่อย",
        "ช่วยเช็กให้หน่อย",
        "ช่วยดูหน่อย",
        "ช่วยหน่อย",
        "ช่วยด้วย",
        "ช่วยที",
        "ช่วยแก้ที",
        "ทำยังไงดี",
        "ทำยังไง",
        "ทำไงดี",
        "แก้ยังไงดี",
        "แก้ยังไง",
        "ต้องทำยังไง",
        "ต้องแก้ยังไง",
        "ภาษาไทย",
        "ซับไทย",
        "แปลไทย",
        "ตัวเกม",
        "โปรแกรม",
        "แอดมิน",
        "ผู้พัฒนา",
        "นะครับ",
        "นะคะ",
        "นะคับ",
        "นะค้าบ",
        "อะครับ",
        "อ่ะครับ",
        "ครับผม",
        "ครับ",
        "ค้าบ",
        "คับ",
        "ค่ะ",
        "คะ",
        "จ้า",
        "จ๊ะ",
        "หน่อย",
        "ด้วย",
        "เลย",
        "ของผม",
        "ของหนู",
        "ของเรา",
        "พี่",
        "แอด",
        "มัน",
        "เกม",
        "ม็อด",
        "mod",
        "ซับ",
        "เมนู",
        "ไทย",
        "นะ",
        "อะ",
        "อ่ะ",
        "งง",
        "มาก",
        "มากเลย",
        "จริงๆ",
        "จริง ๆ",
        "อ่า",
        "เอ่อ",
        "please",
        "help",
        "me",
        "the",
        "game",
        "thai",
        "fix",
    ];
    words.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    words
});

static VAGUE_PHRASES_SORTED: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut phrases = vec![
        "ลงแล้วใช้ไม่ได้",
        "ลงแล้วใช้งานไม่ได้",
        "ลงแล้วไม่ขึ้น",
        "ลงแล้วไม่ได้",
        "ลงแล้วไม่ติด",
        "ลงแล้วไม่เปลี่ยน",
        "ลงแล้วไม่เป็น",
        "ลงแล้วเด้ง",
        "ลงแล้วค้าง",
        "ลงแล้วเข้าไม่ได้",
        "ติดตั้งแล้วใช้ไม่ได้",
        "ติดตั้งแล้วไม่ขึ้น",
        "ติดตั้งแล้วไม่ได้",
        "ติดตั้งแล้วไม่เปลี่ยน",
        "ติดตั้งแล้วไม่แสดง",
        "ติดตั้งเสร็จแล้ว",
        "ลงเสร็จแล้ว",
        "อัปเดตเสร็จแล้ว",
        "ติดตั้งเรียบร้อยแล้ว",
        "ลงเรียบร้อยแล้ว",
        "ติดตั้งเรียบร้อย",
        "ลงเรียบร้อย",
        "เสร็จแล้ว",
        "เรียบร้อยแล้ว",
        "เรียบร้อย",
        "ใช้งานไม่ได้",
        "ใช้ไม่ได้",
        "ใช้ไม่ใด้",
        "ใช่ไม่ได้",
        "ติดตั้งไม่ได้",
        "ลงไม่ได้",
        "เข้าเกมไม่ได้",
        "เข้าไม่ได้",
        "เปิดไม่ได้",
        "เล่นไม่ได้",
        "โหลดไม่ได้",
        "ไม่แสดงผล",
        "ไม่แสดง",
        "ไม่โชว์",
        "ไม่ออก",
        "ยังไม่แสดง",
        "ยังไม่ขึ้น",
        "ยังไม่เปลี่ยน",
        "ยังไม่เป็น",
        "ยังเป็นภาษาอังกฤษ",
        "ยังเป็นอังกฤษ",
        "เป็นภาษาอังกฤษ",
        "เป็นอังกฤษ",
        "ไม่ขึ้น",
        "ไม่เป็น",
        "ไม่ติด",
        "ไม่เปลี่ยน",
        "ไม่ทำงาน",
        "ไม่แปล",
        "ไม่ได้",
        "ยังเหมือนเดิม",
        "เหมือนเดิม",
        "ไม่หาย",
        "แก้ไม่ได้",
        "มีปัญหา",
        "เจอปัญหา",
        "เป็นปัญหา",
        "พัง",
        "เสีย",
        "เพี้ยน",
        "บัค",
        "บั๊ก",
        "เด้ง",
        "ค้าง",
        "not working",
        "doesn't work",
        "doesnt work",
        "cant play",
        "can't play",
        "no thai",
        "broken",
        "error",
        "bug",
        "crash",
        "crashes",
        "help",
        "fix",
    ];
    phrases.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    phrases
});

static WS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("valid ws regex"));

fn is_meaningful_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || ('\u{0e00}'..='\u{0e7f}').contains(&c)
}

fn collapse_repeats(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last: Option<char> = None;
    let mut run = 0usize;
    for ch in text.chars() {
        if Some(ch) == last {
            run += 1;
            if run <= 2 {
                out.push(ch);
            }
        } else {
            last = Some(ch);
            run = 1;
            out.push(ch);
        }
    }
    out
}

fn meaningful_chars(text: &str) -> String {
    collapse_repeats(text)
        .chars()
        .filter(|&c| is_meaningful_char(c))
        .collect()
}

fn strip_phrases(text: &str, phrases: &[&str]) -> String {
    let mut out = text.to_string();
    for phrase in phrases {
        out = out.replace(phrase, " ");
    }
    WS_RE.replace_all(&out, " ").trim().to_string()
}

/// True when the note only contains generic complaints like `'ใช้ไม่ได้'` or `'ไม่ขึ้นภาษาไทย'`.
pub fn is_vague_note(note: &str) -> bool {
    let collapsed = collapse_repeats(note).to_lowercase();
    let norm = WS_RE.replace_all(&collapsed, " ").trim().to_string();
    if norm.is_empty() {
        return true;
    }
    let no_fillers = strip_phrases(&norm, &FILLER_WORDS_SORTED);
    let no_vague = strip_phrases(&no_fillers, &VAGUE_PHRASES_SORTED);
    let concrete = meaningful_chars(&no_vague);
    concrete.chars().count() < MIN_CONCRETE_CHARS
}

pub fn validate_report_input(
    category_id: &str,
    answers: &HashMap<String, String>,
    note: &str,
) -> ValidationResult {
    let Some(cat) = get_category(category_id) else {
        return ValidationResult {
            ok: false,
            field: "category".to_string(),
            message: "กรุณาเลือกหัวข้ออาการที่พบก่อน".to_string(),
            hint: "เลือกหัวข้อที่ตรงกับอาการของคุณมากที่สุด เพื่อให้ระบบช่วยถามรายละเอียดได้ตรงจุด".to_string(),
        };
    };

    for q in &cat.questions {
        let ans = answers.get(q.key).map(|s| s.trim()).unwrap_or("");
        if ans.is_empty() {
            return ValidationResult {
                ok: false,
                field: format!("question:{}", q.key),
                message: format!("กรุณาตอบคำถามเพิ่มเติม: {}", q.label),
                hint: "เลือกตัวเลือกที่ใกล้เคียงกับอาการที่เจอมากที่สุด".to_string(),
            };
        }
    }

    if answers.values().any(|v| v.to_ascii_lowercase().contains("xbox")) {
        return ValidationResult {
            ok: false,
            field: "xbox_unsupported".to_string(),
            message: "เกมเวอร์ชัน Xbox PC / Microsoft Store ไม่รองรับการลงม็อดภาษาไทยจากภายนอก".to_string(),
            hint: "ตัวเกมจากแอป Xbox / Microsoft Store (Xbox Play Anywhere) ไม่โหลดโฟลเดอร์ mods และรองรับเฉพาะม็อดผ่านเมนู Mods ในเกมเท่านั้น จึงไม่ต้องส่งรายงานปัญหานี้ แนะนำให้ใช้ตัวเกมจาก Steam, GOG หรือ Epic Games แทน".to_string(),
        };
    }

    let cleaned = note.trim();
    if cleaned.is_empty() {
        return ValidationResult {
            ok: false,
            field: "note".to_string(),
            message: "กรุณาอธิบายอาการเพิ่มเติมก่อนส่งรายงาน".to_string(),
            hint: cat.example.to_string(),
        };
    }

    let meaningful = meaningful_chars(cleaned);
    let len = meaningful.chars().count();
    if len < MIN_NOTE_CHARS {
        let missing = MIN_NOTE_CHARS - len;
        return ValidationResult {
            ok: false,
            field: "note".to_string(),
            message: format!("รายละเอียดยังสั้นเกินไป (พิมพ์เพิ่มอีกอย่างน้อย {missing} ตัวอักษร)"),
            hint: format!("บอกเพิ่มว่ากดตรงไหน เจออะไรบนหน้าจอ หรือขึ้นข้อความอะไร — {}", cat.example),
        };
    }

    let unique: HashSet<char> = meaningful.to_lowercase().chars().collect();
    if unique.len() < MIN_UNIQUE_CHARS {
        return ValidationResult {
            ok: false,
            field: "note".to_string(),
            message: "ข้อความดูเหมือนเป็นการพิมพ์ตัวอักษรซ้ำ ๆ กรุณาอธิบายอาการที่พบจริง".to_string(),
            hint: cat.example.to_string(),
        };
    }

    if is_vague_note(cleaned) {
        return ValidationResult {
            ok: false,
            field: "note".to_string(),
            message: "คำอธิบายยังกว้างเกินไป (เช่น \"ใช้ไม่ได้\" หรือ \"ไม่ขึ้นภาษาไทย\") ทำให้ทีมงานหาสาเหตุไม่ถูก".to_string(),
            hint: format!("ช่วยระบุเพิ่มให้ชัดเจน เช่น กดปุ่มไหน ขึ้นข้อความอะไร หรือเป็นตรงหน้าจอไหน — {}", cat.example),
        };
    }

    ValidationResult {
        ok: true,
        field: String::new(),
        message: String::new(),
        hint: String::new(),
    }
}

fn decode_text_bytes(raw: &[u8]) -> String {
    if raw.starts_with(&[0xff, 0xfe]) && raw.len() >= 2 {
        let u16s: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    if raw.starts_with(&[0xfe, 0xff]) && raw.len() >= 2 {
        let u16s: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }
    let s = String::from_utf8_lossy(raw);
    s.strip_prefix('\u{feff}').unwrap_or(&s).to_owned()
}

fn read_game_text_language(game_path: Option<&Path>) -> Option<String> {
    for mods_path in settings_paths(game_path) {
        let Some(folder) = mods_path.parent() else {
            continue;
        };
        for name in USER_SETTINGS_FILES {
            let Ok(raw) = std::fs::read(folder.join(name)) else {
                continue;
            };
            let text = decode_text_bytes(&raw);
            let mut in_loc = false;
            for line in text.lines() {
                let s = line.trim();
                if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 {
                    in_loc = s[1..s.len() - 1].trim().eq_ignore_ascii_case("localization");
                    continue;
                }
                if in_loc {
                    if let Some((k, v)) = s.split_once('=') {
                        if k.trim().eq_ignore_ascii_case("requestedtextlanguage")
                            && !v.trim().is_empty()
                        {
                            return Some(v.trim().to_ascii_uppercase());
                        }
                    }
                }
            }
        }
    }
    None
}

fn has_file_named(root: &Path, target_lower: &str) -> bool {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(target_lower))
            {
                return true;
            }
        }
    }
    false
}

pub fn diagnose_quick_fixes(game_path: &str, current_slot: Option<&str>) -> Vec<QuickFixHint> {
    let mut hints = Vec::new();
    let game = if game_path.is_empty() {
        None
    } else {
        Some(identify(Path::new(game_path), ""))
    };

    match game {
        None => {
            hints.push(QuickFixHint {
                code: "game_folder".to_string(),
                title: "ยังไม่ได้เลือกโฟลเดอร์เกมที่รองรับ".to_string(),
                body: "กลับไปหน้าหลักแล้วกดปุ่ม \"เลือก...\" เพื่อชี้ไปที่โฟลเดอร์หลักของเกม The Witcher 3 รุ่น Remastered".to_string(),
            });
        }
        Some(ref g) if g.edition == EDITION_XBOX_UNSUPPORTED || is_xbox_build(&g.path) => {
            hints.push(QuickFixHint {
                code: "xbox_unsupported".to_string(),
                title: "เกมเวอร์ชัน Xbox PC / Microsoft Store ไม่รองรับการลงม็อดจากภายนอก".to_string(),
                body: "ตัวเกมจากแอป Xbox / Microsoft Store (Xbox Play Anywhere) จะไม่โหลดม็อดที่วางในโฟลเดอร์ mods และรองรับเฉพาะม็อดจากเมนู Mods ในเกมเท่านั้น จึงไม่สามารถใช้ตัวติดตั้งภาษาไทยนี้ได้ แนะนำให้ใช้ตัวเกมจาก Steam, GOG หรือ Epic Games แทน".to_string(),
            });
        }
        Some(ref g) if g.edition == EDITION_UNKNOWN || !g.supported() => {
            hints.push(QuickFixHint {
                code: "game_folder".to_string(),
                title: "ยังไม่ได้เลือกโฟลเดอร์เกมที่รองรับ".to_string(),
                body: "กลับไปหน้าหลักแล้วกดปุ่ม \"เลือก...\" เพื่อชี้ไปที่โฟลเดอร์หลักของเกม The Witcher 3 รุ่น Remastered".to_string(),
            });
        }
        Some(ref g) => {
            let st = install_status(g);
            if !st.installed {
                hints.push(QuickFixHint {
                    code: "not_installed".to_string(),
                    title: "ยังไม่ได้ติดตั้งภาษาไทยในโฟลเดอร์เกมนี้".to_string(),
                    body: "โปรแกรมยังไม่พบไฟล์ภาษาไทยในโฟลเดอร์เกมนี้ ลองกลับไปกดปุ่ม \"ติดตั้ง / อัปเดต\" ที่หน้าหลักก่อนนะครับ".to_string(),
                });
            } else {
                let slot = st
                    .options
                    .as_ref()
                    .map(|o| o.slot.as_str())
                    .or(current_slot)
                    .unwrap_or(SLOT_TR);
                if slot == SLOT_TR {
                    if let Some(lang) = read_game_text_language(Some(&g.path)) {
                        if lang != "TR" {
                            hints.push(QuickFixHint {
                                code: "game_language".to_string(),
                                title: "ในเกมยังไม่ได้ตั้งภาษาข้อความเป็น \"ไทย\"".to_string(),
                                body: "ตรวจพบว่าตัวเกมยังตั้งเป็นภาษาอื่นอยู่ ลองเปิดเกมแล้วไปที่ ตั้งค่า (Options) > ภาษา (Language) > เปลี่ยนภาษาข้อความเป็น \"ไทย\"".to_string(),
                            });
                        }
                    }
                }
                if st.game_updated || !st.modified.is_empty() {
                    hints.push(QuickFixHint {
                        code: "reinstall_needed".to_string(),
                        title: "ตัวเกมเพิ่งอัปเดตหรือไฟล์มีการเปลี่ยนแปลง".to_string(),
                        body: "ลองกลับไปกดปุ่ม \"ติดตั้ง / อัปเดต\" ใหม่อีกครั้ง เพื่อให้ภาษาไทยตรงกับตัวเกมเวอร์ชันล่าสุด".to_string(),
                    });
                }
            }

            let has_old_thai = !legacy_mods(g).is_empty()
                || !foreign_thai_mods(g, false).is_empty()
                || !renamed_our_mods(g).is_empty();
            let mut has_other_override = false;
            if let Ok(entries) = std::fs::read_dir(g.mods_dir()) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let mod_path = entry.path();
                    if !mod_path.is_dir() {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if OUR_MODS.contains(&name.as_str())
                        || patch_mod_names().contains(&name.as_str())
                    {
                        continue;
                    }
                    if has_file_named(&mod_path, "tr.w3strings")
                        || has_file_named(&mod_path, "en.w3strings")
                    {
                        has_other_override = true;
                        break;
                    }
                }
            }
            if has_old_thai || has_other_override {
                hints.push(QuickFixHint {
                    code: "conflicting_mods".to_string(),
                    title: "พบม็อดภาษาไทยตัวเก่าหรือม็อดอื่นที่ทับข้อความภาษาไทยอยู่".to_string(),
                    body: "ลองกดปุ่ม \"ติดตั้ง / อัปเดต\" ใหม่อีกครั้ง (โปรแกรมจะช่วยย้ายม็อดภาษาไทยเก่าออกให้) หรือลองปิดม็อดอื่นที่เกี่ยวกับภาษา/ข้อความดูก่อน".to_string(),
                });
            }

            if st.compat.iter().any(|c| c.state != OK) {
                hints.push(QuickFixHint {
                    code: "compat_patch".to_string(),
                    title: "พบม็อดปรับหน้าตาเกมที่ยังไม่ได้ติดตั้งแพตช์ใช้ร่วม (หรือแพตช์เก่ากว่าตัวม็อด)".to_string(),
                    body: "ลองไปที่แท็บ \"แพตช์ใช้ร่วม\" ในหน้าหลัก เปิดสวิตช์ของม็อดที่ใช้อยู่ แล้วกด \"ติดตั้ง / อัปเดต\" ใหม่".to_string(),
                });
            }
        }
    }

    if WINDOWS
        && documents_dir()
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("onedrive")
    {
        hints.push(QuickFixHint {
            code: "onedrive".to_string(),
            title: "โฟลเดอร์เอกสาร (Documents) เชื่อมอยู่กับ OneDrive".to_string(),
            body: "OneDrive อาจทำให้เกมอ่านค่าภาษาไม่ได้หรือเซฟมีปัญหา แนะนำให้ลองหยุดซิงก์ OneDrive กับโฟลเดอร์เอกสารดูก่อน".to_string(),
        });
    }

    hints
}

fn current_username() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default()
}

pub(crate) fn replace_case_insensitive_literal(text: &str, needle: &str, repl: &str) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    let text_lower = text.to_lowercase();
    let needle_lower = needle.to_lowercase();
    if text_lower == text && text.len() == text_lower.len() {
        // fast path when casing didn't change byte offsets
    }
    let mut out = String::with_capacity(text.len());
    let mut pos = 0usize;
    let needle_bytes = needle_lower.as_str();
    while let Some(idx) = text_lower[pos..].find(needle_bytes) {
        let abs = pos + idx;
        if abs <= text.len() && abs + needle_bytes.len() <= text.len() {
            out.push_str(&text[pos..abs]);
            out.push_str(repl);
            pos = abs + needle_bytes.len();
        } else {
            break;
        }
    }
    out.push_str(&text[pos..]);
    out
}

pub(crate) fn safe_filename(name: &str, default_ext: &str) -> String {
    let base_raw = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .trim();
    let user = current_username();
    let base = if user.chars().count() >= 3 {
        replace_case_insensitive_literal(base_raw, &user, "user")
    } else {
        base_raw.to_string()
    };

    let (raw_stem, raw_ext) = match base.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{}", e.to_ascii_lowercase())),
        _ => (base, String::new()),
    };

    let mut stem: String = raw_stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '-' || c == '.' || c == ' '
                || ('\u{0e00}'..='\u{0e7f}').contains(&c)
            {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Collapse consecutive underscores like `[^\w\-. ]+`
    let mut clean_stem = String::with_capacity(stem.len());
    let mut prev_us = false;
    for ch in stem.chars() {
        if ch == '_' {
            if !prev_us {
                clean_stem.push(ch);
            }
            prev_us = true;
        } else {
            prev_us = false;
            clean_stem.push(ch);
        }
    }
    stem = clean_stem.trim_matches(|c| c == ' ' || c == '.' || c == '_').to_string();
    if stem.is_empty() {
        stem = "file".to_string();
    }
    let truncated_stem: String = stem.chars().take(64).collect();
    let ext = if raw_ext.is_empty() {
        default_ext.to_ascii_lowercase()
    } else {
        raw_ext
    };
    format!("{truncated_stem}{ext}")
}

fn mime_for_ext(ext: &str) -> Option<(&'static str, bool)> {
    match ext {
        ".png" => Some(("image/png", true)),
        ".jpg" | ".jpeg" => Some(("image/jpeg", true)),
        ".webp" => Some(("image/webp", true)),
        ".bmp" => Some(("image/bmp", true)),
        ".txt" | ".log" | ".settings" => Some(("text/plain; charset=utf-8", false)),
        ".json" => Some(("application/json", false)),
        ".zip" => Some(("application/zip", false)),
        _ => None,
    }
}

fn encode_jpeg_resized(img: image::DynamicImage) -> Result<(Vec<u8>, &'static str, &'static str), String> {
    let (w, h) = img.dimensions();
    let resized = if w.max(h) > MAX_IMAGE_DIM {
        let scale = MAX_IMAGE_DIM as f64 / w.max(h) as f64;
        let nw = (w as f64 * scale).round().max(1.0) as u32;
        let nh = (h as f64 * scale).round().max(1.0) as u32;
        img.resize_exact(nw, nh, FilterType::Lanczos3)
    } else {
        img
    };
    let rgb = resized.to_rgb8();
    let mut buf = Cursor::new(Vec::new());
    let mut enc = JpegEncoder::new_with_quality(&mut buf, 85);
    enc.encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok((buf.into_inner(), ".jpg", "image/jpeg"))
}

fn check_attachment_limits(new_size: usize, existing: &[Attachment]) -> Result<(), String> {
    if existing.len() >= MAX_ATTACHMENTS {
        return Err(format!(
            "แนบไฟล์ได้สูงสุด {MAX_ATTACHMENTS} ไฟล์เท่านั้น (ลบไฟล์เดิมออกก่อนถ้าต้องการเปลี่ยน)"
        ));
    }
    let total: usize = existing.iter().map(|a| a.size()).sum::<usize>() + new_size;
    if total > MAX_ATTACHMENTS_TOTAL_BYTES {
        let mb = MAX_ATTACHMENTS_TOTAL_BYTES / (1024 * 1024);
        return Err(format!(
            "ขนาดไฟล์แนบรวมเกิน {mb} MB กรุณาลดจำนวนหรือเลือกไฟล์ที่เล็กลง"
        ));
    }
    Ok(())
}

pub fn prepare_attachment(path: &Path, existing: &[Attachment]) -> Result<Attachment, String> {
    if !path.is_file() {
        return Err("ไม่พบไฟล์ที่เลือก".to_string());
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_ascii_lowercase()))
        .unwrap_or_default();
    let Some((mime, is_image)) = mime_for_ext(&ext) else {
        return Err(
            "ไม่รองรับไฟล์ชนิดนี้ — แนบได้เฉพาะรูปภาพ (.png .jpg .webp .bmp) หรือไฟล์ข้อความ/ตั้งค่า/ซิป (.txt .log .settings .json .zip)".to_string(),
        );
    };
    if existing.len() >= MAX_ATTACHMENTS {
        return Err(format!(
            "แนบไฟล์ได้สูงสุด {MAX_ATTACHMENTS} ไฟล์เท่านั้น (ลบไฟล์เดิมออกก่อนถ้าต้องการเปลี่ยน)"
        ));
    }
    let raw = std::fs::read(path).map_err(|e| format!("ไม่สามารถอ่านไฟล์: {e}"))?;
    if raw.is_empty() {
        return Err("ไฟล์ที่เลือกไม่มีข้อมูล (ขนาด 0 ไบต์)".to_string());
    }
    let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");

    if is_image {
        let img = image::load_from_memory(&raw).map_err(|_| {
            format!("ไม่สามารถอ่านไฟล์รูปภาพนี้ได้: {filename}")
        })?;
        let (w, h) = img.dimensions();
        let needs_opt =
            ext == ".bmp" || w.max(h) > MAX_IMAGE_DIM || raw.len() > COMPRESS_THRESHOLD;
        let (data, out_ext, out_mime) = if needs_opt {
            let (enc_data, enc_ext, enc_mime) = encode_jpeg_resized(img)?;
            if ext != ".bmp" && w.max(h) <= MAX_IMAGE_DIM && raw.len() <= enc_data.len() {
                (raw, ext.as_str(), mime)
            } else {
                (enc_data, enc_ext, enc_mime)
            }
        } else {
            (raw, ext.as_str(), mime)
        };
        check_attachment_limits(data.len(), existing)?;
        let safe = safe_filename(filename, out_ext);
        let stem = safe.rsplit_once('.').map(|(s, _)| s).unwrap_or(&safe);
        return Ok(Attachment {
            name: format!("{stem}{out_ext}"),
            content_type: out_mime.to_string(),
            data,
            is_image: true,
        });
    }

    check_attachment_limits(raw.len(), existing)?;
    Ok(Attachment {
        name: safe_filename(filename, &ext),
        content_type: mime.to_string(),
        data: raw,
        is_image: false,
    })
}

pub fn prepare_clipboard_image_bytes(
    image_bytes: &[u8],
    existing: &[Attachment],
    index: usize,
) -> Result<Attachment, String> {
    if existing.len() >= MAX_ATTACHMENTS {
        return Err(format!(
            "แนบไฟล์ได้สูงสุด {MAX_ATTACHMENTS} ไฟล์เท่านั้น (ลบไฟล์เดิมออกก่อนถ้าต้องการเปลี่ยน)"
        ));
    }
    let img = image::load_from_memory(image_bytes)
        .map_err(|_| "ไม่สามารถอ่านรูปภาพจากคลิปบอร์ดได้".to_string())?;
    let (data, out_ext, mime) = encode_jpeg_resized(img)?;
    check_attachment_limits(data.len(), existing)?;
    Ok(Attachment {
        name: format!("screenshot_{index}{out_ext}"),
        content_type: mime.to_string(),
        data,
        is_image: true,
    })
}

pub fn format_size(size_bytes: usize) -> String {
    if size_bytes < 1024 {
        format!("{size_bytes} B")
    } else if size_bytes < 1024 * 1024 {
        format!("{:.0} KB", size_bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", size_bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Map server HTTP status + payload into user-friendly Thai messages without leaking raw English errors.
pub fn friendly_upload_error(status: u16, body: &str, has_attachments: bool) -> String {
    let low = body.to_ascii_lowercase();
    if status == 400 {
        if low.contains("not a thaiw3setup report") && has_attachments {
            return "เซิร์ฟเวอร์รับแจ้งปัญหายังไม่เปิดรับไฟล์แนบในตอนนี้ (ลองส่งแบบไม่แนบไฟล์ก่อน)".to_string();
        }
        if low.contains("unsupported attachment") {
            return "ชนิดไฟล์แนบไม่รองรับ กรุณาเลือกไฟล์รูปภาพหรือไฟล์ข้อความอีกครั้ง".to_string();
        }
        return "ข้อมูลรายงานไม่ถูกต้อง กรุณาตรวจสอบและลองใหม่อีกครั้ง".to_string();
    }
    if status == 429 {
        return "ส่งรายงานถี่เกินไป กรุณารอสักครู่แล้วลองใหม่อีกครั้ง".to_string();
    }
    "ระบบรับแจ้งปัญหาขัดข้องชั่วคราว กรุณาลองใหม่ภายหลัง".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guided_validation_and_vague_guard() {
        assert_eq!(categories().len(), 7);

        let r_no_cat = validate_report_input(
            "",
            &HashMap::new(),
            "ข้อความยาวพอสมควรแต่อย่าลืมเลือกหมวดก่อน",
        );
        assert!(!r_no_cat.ok && r_no_cat.field == "category");

        let mut partial = HashMap::new();
        partial.insert("what_shows".to_string(), "เป็นภาษาอังกฤษทั้งหมด".to_string());
        let r_no_ans = validate_report_input(
            "no_thai",
            &partial,
            "กดติดตั้งแล้วเข้าเกมตั้งค่าเป็นภาษาไทยแล้วแต่ซับยังเป็นอังกฤษ",
        );
        assert!(!r_no_ans.ok && r_no_ans.field.starts_with("question:"));

        let mut full = HashMap::new();
        full.insert(
            "what_shows".into(),
            "เป็นภาษาอังกฤษทั้งหมด (ทั้งเมนูและซับบทพูด)".into(),
        );
        full.insert("game_lang_set".into(), "เปลี่ยนเป็น \"ไทย\" ในเกมแล้ว".into());
        full.insert("store".into(), "Steam".into());

        for bad in [
            "",
            "ใช้ไม่ได้",
            "ไม่ขึ้นภาษาไทย",
            "ลงแล้วใช้ไม่ได้",
            "ลงแล้วใช้ไม่ได้ครับ",
            "ลงแล้วใช้ไม่ได้ ไม่ขึ้นภาษาไทย ช่วยหน่อยครับ",
            "ลงแล้วไม่ขึ้นภาษาไทยเลยครับ แอดมินช่วยดูให้หน่อย",
            "ติดตั้งเสร็จแล้ว ไม่แสดงภาษาไทย",
            "ลงเสร็จแล้ว ยังเป็นภาษาอังกฤษ",
            "ติดตั้งเรียบร้อยแล้ว ไม่โชว์ภาษาไทยเลยครับ",
            "กกกกกกกกกกกกกกกกกกกกกกกกกก",
            "....................!!!!",
            "121212121212121212121212",
        ] {
            let res = validate_report_input("no_thai", &full, bad);
            assert!(!res.ok && res.field == "note", "expected rejection for: {bad}");
        }

        let good = "กดติดตั้งเสร็จแล้ว เข้าเกมผ่าน Steam ไปตั้งค่าเลือกคำว่า ไทย แล้ว แต่พอโหลดเซฟเข้ามาเมนูและซับยังเป็นอังกฤษทั้งหมด";
        let ok_res = validate_report_input("no_thai", &full, good);
        assert!(ok_res.ok, "unexpected failure: {:?}", ok_res);

        let mut xbox_ans = full.clone();
        xbox_ans.insert("store".into(), "Xbox / Microsoft Store".into());
        let xbox_res = validate_report_input("no_thai", &xbox_ans, good);
        assert!(!xbox_res.ok && xbox_res.field == "xbox_unsupported");
    }

    #[test]
    fn quick_fix_hints_have_no_jargon() {
        let hints = diagnose_quick_fixes("", None);
        assert!(hints.iter().any(|h| h.code == "game_folder"));
        for h in hints {
            let low = format!("{} {}", h.title, h.body).to_ascii_lowercase();
            for jargon in ["w3strings", "redswf", "mods.settings", "traceback"] {
                assert!(!low.contains(jargon), "jargon {jargon} in {:?}", h);
            }
        }

        let dir = std::env::temp_dir().join(format!(
            "thaiw3_rg_xbox_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let content = dir.join("XboxGames/The Witcher 3/Content");
        std::fs::create_dir_all(content.join("content/content0")).unwrap();
        std::fs::create_dir_all(content.join("bin/gaming.desktop.x64")).unwrap();
        let xbox_hints = diagnose_quick_fixes(content.to_str().unwrap(), Some("en"));
        assert!(xbox_hints.iter().any(|h| h.code == "xbox_unsupported"));
        for h in &xbox_hints {
            let low = format!("{} {}", h.title, h.body).to_ascii_lowercase();
            for jargon in ["w3strings", "redswf", "mods.settings", "traceback"] {
                assert!(!low.contains(jargon), "jargon {jargon} in {:?}", h);
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn attachment_resize_limits_and_types() {
        let dir = std::env::temp_dir().join(format!(
            "thaiw3_rg_{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        let big_img = image::RgbImage::from_pixel(2600, 1600, image::Rgb([40, 80, 120]));
        let big_png = dir.join("shot_big.png");
        big_img.save(&big_png).unwrap();

        let att_img = prepare_attachment(&big_png, &[]).unwrap();
        assert!(att_img.is_image && att_img.size() > 0);
        let loaded = image::load_from_memory(&att_img.data).unwrap();
        assert!(loaded.width().max(loaded.height()) <= MAX_IMAGE_DIM);

        for bad in ["evil.exe", "xss.svg", "page.html"] {
            let p = dir.join(bad);
            std::fs::write(&p, b"hello").unwrap();
            assert!(prepare_attachment(&p, &[]).is_err(), "should reject {bad}");
        }

        let txt = dir.join("notes.txt");
        std::fs::write(&txt, "hello log").unwrap();
        let att_txt = prepare_attachment(&txt, &[]).unwrap();
        assert!(!att_txt.is_image && att_txt.name == "notes.txt");

        let five = vec![
            att_txt.clone(),
            att_txt.clone(),
            att_txt.clone(),
            att_txt.clone(),
            att_txt.clone(),
        ];
        assert!(prepare_attachment(&txt, &five).is_err());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn friendly_upload_errors_hide_raw_english() {
        let m1 = friendly_upload_error(400, "{\"error\":\"not a ThaiW3Setup report\"}", true);
        assert!(m1.contains("ยังไม่เปิดรับไฟล์แนบ") && !m1.contains("ThaiW3Setup report"));
        let m2 = friendly_upload_error(400, "{\"error\":\"unsupported attachment type: .exe\"}", true);
        assert!(m2.contains("ไม่รองรับ") && !m2.contains("unsupported"));
        let m3 = friendly_upload_error(429, "{\"error\":\"too many reports\"}", false);
        assert!(m3.contains("ถี่เกินไป"));
        let m4 = friendly_upload_error(500, "internal error", false);
        assert!(m4.contains("ขัดข้องชั่วคราว") && !m4.contains("500"));
    }
}
