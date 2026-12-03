// Receives problem reports from ThaiW3Setup (no login for users) and stores them in R2.
// POST /report        plain-text or multipart/form-data (report + up to 5 attachments), returns {"id": "..."}
// GET  /              filterable list of reports (admin, HTTP Basic auth with ADMIN_PASSWORD)
// GET  /r/<key>       HTML report viewer with inline images & attachments (?raw=1 for plain text) (admin)
// GET  /a/<key>       attachment file download/preview (admin)
// Reports from macOS are also posted, minus contact & attachments, as a comment on the public testing issue.

const MAX_REPORT_BYTES = 256 * 1024;
const MAX_ATTACHMENTS = 5;
const MAX_ATTACHMENTS_TOTAL_BYTES = 10 * 1024 * 1024;
const MAX_MULTIPART_BYTES = 12 * 1024 * 1024;
const MAGIC = "ThaiW3Setup report";
const PREFIX = "reports/";
const ATT_PREFIX = "attachments/";
const FORWARDED = "forwarded/";
const LIST_LIMIT = 300;
// anyone can POST a report, so cap what lands on the public issue
const FORWARD_PER_DAY = 20;
// GitHub rejects comments over 65536 characters
const COMMENT_CHARS = 60000;

const ALLOWED_EXT_MIME: Record<string, string> = {
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".txt": "text/plain; charset=utf-8",
  ".log": "text/plain; charset=utf-8",
  ".settings": "text/plain; charset=utf-8",
  ".json": "application/json",
  ".zip": "application/zip",
};

const INLINE_IMAGE_MIMES = new Set(["image/png", "image/jpeg", "image/webp"]);

interface AttachmentMeta {
  key: string;
  name: string;
  type: string;
  size: number;
}

export default {
  async fetch(request, env, ctx): Promise<Response> {
    const url = new URL(request.url);
    try {
      if (url.pathname === "/report") {
        return request.method === "POST" ? await receive(request, env, ctx) : text("method not allowed", 405);
      }
      if (request.method !== "GET") {
        return text("method not allowed", 405);
      }
      if (!(await authorized(request, env))) {
        return new Response("login required", {
          status: 401,
          headers: { "WWW-Authenticate": 'Basic realm="ThaiW3Setup reports", charset="UTF-8"' },
        });
      }
      if (url.pathname === "/") {
        return await listReports(env);
      }
      if (url.pathname.startsWith("/r/")) {
        return await showReport(env, decodeURIComponent(url.pathname.slice(3)), url.searchParams.get("raw") === "1");
      }
      if (url.pathname.startsWith("/a/")) {
        return await serveAttachment(env, decodeURIComponent(url.pathname.slice(3)));
      }
      return text("not found", 404);
    } catch (err) {
      console.error(JSON.stringify({ message: "unhandled", error: String(err), path: url.pathname }));
      return text("internal error", 500);
    }
  },
} satisfies ExportedHandler<Env>;

async function receive(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  const ip = request.headers.get("cf-connecting-ip") ?? "unknown";
  const { success } = await env.REPORT_LIMITER.limit({ key: ip });
  if (!success) {
    return json({ error: "too many reports, try again in a minute" }, 429);
  }

  const now = new Date();
  const id = crypto.randomUUID().slice(0, 8);
  const stamp = now.toISOString();
  const datePart = stamp.slice(0, 10);
  const timePart = stamp.slice(11, 19).replaceAll(":", "");
  const contentType = (request.headers.get("content-type") ?? "").toLowerCase();

  let report = "";
  let reportBytes = 0;
  const attachmentsMeta: AttachmentMeta[] = [];

  if (contentType.includes("multipart/form-data")) {
    const declared = Number(request.headers.get("content-length") ?? "0");
    if (declared > MAX_MULTIPART_BYTES) {
      return json({ error: "upload too large" }, 413);
    }
    let form: FormData;
    try {
      form = await request.formData();
    } catch {
      return json({ error: "invalid multipart upload" }, 400);
    }
    const reportField = form.get("report");
    if (typeof reportField !== "string") {
      return json({ error: "missing report field" }, 400);
    }
    const encoded = new TextEncoder().encode(reportField);
    if (encoded.byteLength > MAX_REPORT_BYTES) {
      return json({ error: "report too large" }, 413);
    }
    report = reportField;
    reportBytes = encoded.byteLength;
    if (!report.startsWith(MAGIC)) {
      return json({ error: "not a ThaiW3Setup report" }, 400);
    }

    const rawFiles = form.getAll("file").filter((entry): entry is File => typeof entry !== "string");
    if (rawFiles.length > MAX_ATTACHMENTS) {
      return json({ error: `too many attachments (max ${MAX_ATTACHMENTS})` }, 400);
    }
    let totalAttBytes = 0;
    const prepared: Array<{ file: File; safeName: string; mime: string }> = [];
    for (let i = 0; i < rawFiles.length; i++) {
      const f = rawFiles[i];
      if (f.size <= 0) {
        return json({ error: "empty attachment" }, 400);
      }
      totalAttBytes += f.size;
      if (totalAttBytes > MAX_ATTACHMENTS_TOTAL_BYTES) {
        return json({ error: "attachments exceed 10 MB limit" }, 413);
      }
      const ext = fileExt(f.name);
      const mime = ALLOWED_EXT_MIME[ext];
      if (!mime) {
        return json({ error: `unsupported attachment type: ${ext || "(none)"}` }, 400);
      }
      const safeName = sanitizeFilename(f.name, `file_${i + 1}${ext}`);
      prepared.push({ file: f, safeName, mime });
    }

    for (let i = 0; i < prepared.length; i++) {
      const { file, safeName, mime } = prepared[i];
      const attKey = `${ATT_PREFIX}${datePart}/${timePart}-${id}/${i + 1}-${safeName}`;
      await env.REPORTS.put(attKey, await file.arrayBuffer(), {
        httpMetadata: { contentType: mime },
        customMetadata: { reportId: id, name: safeName },
      });
      attachmentsMeta.push({ key: attKey, name: safeName, type: mime, size: file.size });
    }
  } else {
    const declared = Number(request.headers.get("content-length") ?? "0");
    if (declared > MAX_REPORT_BYTES) {
      return json({ error: "report too large" }, 413);
    }
    const body = await readLimited(request, MAX_REPORT_BYTES);
    if (body === null) {
      return json({ error: "report too large" }, 413);
    }
    report = new TextDecoder().decode(body);
    reportBytes = body.byteLength;
    if (!report.startsWith(MAGIC)) {
      return json({ error: "not a ThaiW3Setup report" }, 400);
    }
  }

  const key = `${PREFIX}${datePart}/${timePart}-${id}.txt`;
  const country = typeof request.cf?.country === "string" ? request.cf.country : "";
  const os = osOf(report);
  const customMetadata: Record<string, string> = {
    id,
    app: field(report, "app"),
    game: field(report, "game version"),
    contact: field(report, "contact"),
    category: field(report, "category"),
    summary: field(report, "summary"),
    country,
    os,
  };
  if (attachmentsMeta.length > 0) {
    const metaJson = JSON.stringify(attachmentsMeta);
    if (metaJson.length <= 1400) {
      customMetadata.attachments = metaJson;
    } else {
      // keep keys intact even if filenames were unusually long
      customMetadata.attachments = JSON.stringify(
        attachmentsMeta.map((a, idx) => ({ ...a, name: a.name.slice(0, 32) || `file_${idx + 1}` })),
      );
    }
  }

  await env.REPORTS.put(key, report, {
    httpMetadata: { contentType: "text/plain; charset=utf-8" },
    customMetadata,
  });
  console.log(
    JSON.stringify({ message: "report stored", key, bytes: reportBytes, os, attachments: attachmentsMeta.length }),
  );
  if (os === "macos" && env.GITHUB_TOKEN) {
    ctx.waitUntil(forwardToIssue(env, id, stamp, report, attachmentsMeta.length));
  }
  return json({ id, attachments: attachmentsMeta.length }, 201);
}

// the header line is labelled "windows" for historical reasons; it carries platform.platform() on every OS
function osOf(report: string): string {
  return /^(macos|darwin)/i.test(field(report, "windows")) ? "macos" : "windows";
}

function fileExt(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? "";
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot).toLowerCase() : "";
}

function sanitizeFilename(name: string, fallback: string): string {
  const base = (name.split(/[\\/]/).pop() ?? "").trim();
  const dot = base.lastIndexOf(".");
  const rawStem = dot > 0 ? base.slice(0, dot) : base;
  const ext = dot > 0 ? base.slice(dot).toLowerCase() : "";
  const cleanStem = rawStem.replace(/[^A-Za-z0-9._-]+/g, "_").replace(/^[._]+|[._]+$/g, "").slice(0, 48);
  return cleanStem && ext ? `${cleanStem}${ext}` : fallback;
}

async function forwardToIssue(
  env: Env,
  id: string,
  stamp: string,
  report: string,
  attachmentCount: number,
): Promise<void> {
  const day = `${FORWARDED}${stamp.slice(0, 10)}/`;
  try {
    const today = await env.REPORTS.list({ prefix: day, limit: FORWARD_PER_DAY });
    if (today.objects.length >= FORWARD_PER_DAY) {
      console.log(JSON.stringify({ message: "forward skipped, daily cap reached", id }));
      return;
    }
    const res = await fetch(`https://api.github.com/repos/${env.ISSUE_REPO}/issues/${env.ISSUE_NUMBER}/comments`, {
      method: "POST",
      headers: {
        authorization: `Bearer ${env.GITHUB_TOKEN}`,
        accept: "application/vnd.github+json",
        "content-type": "application/json",
        "user-agent": "thaiw3setup-report",
        "x-github-api-version": "2022-11-28",
      },
      body: JSON.stringify({ body: issueComment(id, report, attachmentCount) }),
    });
    if (!res.ok) {
      console.error(JSON.stringify({ message: "forward failed", id, status: res.status, body: (await res.text()).slice(0, 500) }));
      return;
    }
    const comment = (await res.json()) as { html_url?: string };
    await env.REPORTS.put(`${day}${id}`, comment.html_url ?? "");
    console.log(JSON.stringify({ message: "report forwarded", id, url: comment.html_url }));
  } catch (err) {
    console.error(JSON.stringify({ message: "forward failed", id, error: String(err) }));
  }
}

function issueComment(id: string, report: string, attachmentCount: number): string {
  const wantsContact = field(report, "contact") !== "";
  const category = field(report, "category");
  // the contact line is private; the full report, contact & attachments stay in R2
  let body = report.split("\n").filter((l) => !/^contact:/i.test(l)).join("\n").replaceAll("````", "` ` ` `");
  let cut = "";
  if (body.length > COMMENT_CHARS) {
    body = body.slice(0, COMMENT_CHARS);
    cut = `\n\nรายงานยาวเกินไป ตัดเหลือ ${COMMENT_CHARS} ตัวอักษร ฉบับเต็มอยู่ในที่เก็บรายงาน id \`${id}\``;
  }
  const lines = [
    `### รายงานจาก Mac \`${id}\``,
    "",
    `- แอป: ${field(report, "app") || "?"}`,
    `- เกม: ${field(report, "game version") || "?"}`,
    `- ระบบ: ${field(report, "windows") || "?"}`,
  ];
  if (category) {
    lines.push(`- หมวดปัญหา: ${category}`);
  }
  if (attachmentCount > 0) {
    lines.push(`- ไฟล์แนบ: ${attachmentCount} ไฟล์ (เก็บไว้ในที่เก็บรายงานส่วนตัว)`);
  }
  lines.push(
    `- ขอให้ติดต่อกลับ: ${wantsContact ? "ใช่ (ช่องทางติดต่อไม่แสดงที่นี่)" : "ไม่"}`,
    "",
    "<details><summary>รายงานเต็ม</summary>",
    "",
    "````text",
    body,
    "````",
    "",
    "</details>",
  );
  return lines.join("\n") + cut;
}

async function readLimited(request: Request, limit: number): Promise<Uint8Array | null> {
  if (!request.body) {
    return new Uint8Array();
  }
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) {
      break;
    }
    size += value.byteLength;
    if (size > limit) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
  const out = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return out;
}

function field(report: string, name: string): string {
  const line = report.split("\n", 40).find((l) => l.toLowerCase().startsWith(`${name}:`));
  return line ? line.slice(name.length + 1).trim().slice(0, 120) : "";
}

function parseAttachmentsMeta(raw: string | undefined): AttachmentMeta[] {
  if (!raw) {
    return [];
  }
  try {
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed.filter(
      (x): x is AttachmentMeta =>
        x && typeof x.key === "string" && typeof x.name === "string" && typeof x.type === "string" && typeof x.size === "number",
    );
  } catch {
    return [];
  }
}

function parseSections(report: string): Record<string, string> {
  const sections: Record<string, string> = {};
  let current = "";
  let buf: string[] = [];
  for (const line of report.split("\n")) {
    const m = /^\[([^\]]+)\](?:\s+.*)?$/.exec(line);
    if (m) {
      if (current) {
        sections[current] = buf.join("\n").trim();
      }
      current = m[1].toLowerCase();
      buf = [];
    } else if (current) {
      buf.push(line);
    }
  }
  if (current) {
    sections[current] = buf.join("\n").trim();
  }
  return sections;
}

async function authorized(request: Request, env: Env): Promise<boolean> {
  const expected = env.ADMIN_PASSWORD;
  const header = request.headers.get("authorization") ?? "";
  if (!expected || !header.startsWith("Basic ")) {
    return false;
  }
  let decoded: string;
  try {
    decoded = atob(header.slice(6));
  } catch {
    return false;
  }
  const password = decoded.slice(decoded.indexOf(":") + 1);
  const encoder = new TextEncoder();
  const [a, b] = await Promise.all([
    crypto.subtle.digest("SHA-256", encoder.encode(password)),
    crypto.subtle.digest("SHA-256", encoder.encode(expected)),
  ]);
  return crypto.subtle.timingSafeEqual(a, b);
}

async function listReports(env: Env): Promise<Response> {
  const objects: R2Object[] = [];
  let cursor: string | undefined;
  do {
    const page = await env.REPORTS.list({ prefix: PREFIX, cursor, include: ["customMetadata"] });
    objects.push(...page.objects);
    cursor = page.truncated ? page.cursor : undefined;
  } while (cursor && objects.length < 5000);
  objects.sort((x, y) => (x.key < y.key ? 1 : -1));

  const shown = objects.slice(0, LIST_LIMIT);
  const categories = new Set<string>();
  const rows = shown.map((o) => {
    const m = o.customMetadata ?? {};
    const contact = m.contact ?? "";
    const category = m.category ?? "";
    const summary = m.summary ?? "";
    const atts = parseAttachmentsMeta(m.attachments);
    if (category) {
      categories.add(category);
    }
    const attBadge = atts.length > 0 ? `<span class="badge">📎 ${atts.length}</span>` : "";
    return (
      `<tr class="${contact ? "contact" : ""}" data-cat="${esc(category)}" data-contact="${contact ? "1" : "0"}" data-att="${atts.length > 0 ? "1" : "0"}">`
      + `<td class="nowrap">${esc(formatThaiTime(o.uploaded))}</td>`
      + `<td class="nowrap"><a href="/r/${encodeURIComponent(o.key)}">${esc(m.id ?? o.key)}</a></td>`
      + `<td>${category ? `<span class="cat">${esc(category)}</span>` : '<span class="muted">-</span>'}</td>`
      + `<td class="sum">${summary ? esc(summary) : '<span class="muted">-</span>'}</td>`
      + `<td class="nowrap">${attBadge}</td>`
      + `<td>${esc(contact)}</td>`
      + `<td class="nowrap">${esc(m.app ?? "")}</td>`
      + `<td class="nowrap">${esc(m.game ?? "")}</td>`
      + `<td class="nowrap">${esc(m.os ?? "")}</td>`
      + `<td class="nowrap">${(o.size / 1024).toFixed(1)} KB</td>`
      + `</tr>`
    );
  });

  const waiting = shown.filter((o) => o.customMetadata?.contact).length;
  const withFiles = shown.filter((o) => parseAttachmentsMeta(o.customMetadata?.attachments).length > 0).length;
  const catOptions = Array.from(categories)
    .sort()
    .map((c) => `<option value="${esc(c)}">${esc(c)}</option>`)
    .join("");

  const html = `<!doctype html>
<meta charset="utf-8">
<title>ThaiW3Setup reports</title>
<style>
  body { font: 14px/1.45 system-ui, -apple-system, sans-serif; margin: 20px; color: #1c1c1c; background: #fafafa; }
  h1 { margin: 0 0 6px; font-size: 20px; }
  .meta { color: #555; margin: 0 0 14px; }
  .filters { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; margin-bottom: 14px; padding: 10px 12px; background: #fff; border: 1px solid #ddd; border-radius: 8px; }
  .filters input[type="search"], .filters select { padding: 6px 10px; border: 1px solid #ccc; border-radius: 6px; font: inherit; }
  .filters input[type="search"] { min-width: 240px; }
  .filters label { display: inline-flex; align-items: center; gap: 5px; cursor: pointer; }
  table { border-collapse: collapse; width: 100%; background: #fff; border: 1px solid #ddd; }
  td, th { border: 1px solid #e2e2e2; padding: 6px 8px; text-align: left; vertical-align: top; }
  th { background: #f3f4f6; position: sticky; top: 0; }
  tr.contact td { background: #fff8db; }
  tr:hover td { background: #eef6ff; }
  .nowrap { white-space: nowrap; }
  .sum { max-width: 340px; word-break: break-word; }
  .cat { display: inline-block; padding: 2px 7px; border-radius: 999px; background: #e8f0fe; color: #1a5fb4; font-size: 12px; font-weight: 600; }
  .badge { display: inline-block; padding: 2px 7px; border-radius: 999px; background: #e6f4ea; color: #137333; font-size: 12px; font-weight: 600; }
  .muted { color: #999; }
</style>
<h1>ThaiW3Setup reports</h1>
<p class="meta">ทั้งหมด ${objects.length} รายงาน (แสดงล่าสุด ${shown.length} รายการ · เวลาไทย ICT) · ขอติดต่อกลับ ${waiting} · มีไฟล์แนบ ${withFiles}</p>
<div class="filters">
  <input id="q" type="search" placeholder="ค้นหารหัส, สรุป, ช่องทางติดต่อ, เกม...">
  <select id="cat"><option value="">ทุกหมวดปัญหา</option>${catOptions}</select>
  <label><input id="onlyContact" type="checkbox"> เฉพาะขอติดต่อกลับ</label>
  <label><input id="onlyAtt" type="checkbox"> เฉพาะมีไฟล์แนบ</label>
  <span id="shownCount" class="muted"></span>
</div>
<table>
  <thead>
    <tr><th>เวลา (ไทย)</th><th>รหัส</th><th>หมวดปัญหา</th><th>สรุปอาการ</th><th>ไฟล์แนบ</th><th>ติดต่อกลับ</th><th>แอป</th><th>เกม</th><th>OS</th><th>ขนาด</th></tr>
  </thead>
  <tbody id="rows">${rows.join("")}</tbody>
</table>
<script>
const q = document.getElementById("q");
const cat = document.getElementById("cat");
const onlyContact = document.getElementById("onlyContact");
const onlyAtt = document.getElementById("onlyAtt");
const tbody = document.getElementById("rows");
const shownCount = document.getElementById("shownCount");
function applyFilter() {
  const term = q.value.trim().toLowerCase();
  const cVal = cat.value;
  let visible = 0;
  for (const tr of tbody.rows) {
    const ok = (!term || tr.textContent.toLowerCase().includes(term))
      && (!cVal || tr.dataset.cat === cVal)
      && (!onlyContact.checked || tr.dataset.contact === "1")
      && (!onlyAtt.checked || tr.dataset.att === "1");
    tr.style.display = ok ? "" : "none";
    if (ok) visible++;
  }
  shownCount.textContent = "แสดง " + visible + " รายการ";
}
for (const el of [q, cat, onlyContact, onlyAtt]) el.addEventListener("input", applyFilter);
applyFilter();
</script>`;
  return new Response(html, {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
    },
  });
}

/** ``YYYY-MM-DD HH:MM:SS`` in Asia/Bangkok (ICT = UTC+7, no DST). */
function formatThaiTime(d: Date): string {
  return new Date(d.getTime() + 7 * 3600_000).toISOString().replace("T", " ").slice(0, 19);
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function showReport(env: Env, key: string, rawMode: boolean): Promise<Response> {
  if (!key.startsWith(PREFIX) || key.includes("..")) {
    return text("not found", 404);
  }
  const obj = await env.REPORTS.get(key);
  if (!obj) {
    return text("not found", 404);
  }
  if (rawMode) {
    return new Response(obj.body, {
      headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store" },
    });
  }

  const reportText = await obj.text();
  const m = obj.customMetadata ?? {};
  const atts = parseAttachmentsMeta(m.attachments);
  const sections = parseSections(reportText);
  const id = m.id || key;
  const rawUrl = `/r/${encodeURIComponent(key)}?raw=1`;

  const metaPills: string[] = [
    `<span><strong>เวลาไทย:</strong> ${esc(formatThaiTime(obj.uploaded))}</span>`,
    `<span><strong>แอป:</strong> ${esc(m.app || field(reportText, "app") || "-")}</span>`,
    `<span><strong>เกม:</strong> ${esc(m.game || field(reportText, "game version") || "-")}</span>`,
    `<span><strong>OS:</strong> ${esc(m.os || "-")}</span>`,
    `<span><strong>ประเทศ:</strong> ${esc(m.country || "-")}</span>`,
  ];
  if (m.category || field(reportText, "category")) {
    metaPills.unshift(`<span class="cat">${esc(m.category || field(reportText, "category"))}</span>`);
  }

  const contactCard = m.contact
    ? `<div class="card warn"><strong>ช่องทางติดต่อกลับ:</strong> ${esc(m.contact)}</div>`
    : "";

  const userCards: string[] = [];
  if (sections["guided answers"]) {
    userCards.push(`<div class="card"><h3>คำตอบจากคำถามย่อย</h3><pre class="prose">${esc(sections["guided answers"])}</pre></div>`);
  }
  if (sections["captured error"]) {
    userCards.push(`<div class="card err"><h3>ข้อความผิดพลาดที่จับได้อัตโนมัติ</h3><pre class="prose">${esc(sections["captured error"])}</pre></div>`);
  }
  if (sections["user note"]) {
    userCards.push(`<div class="card primary"><h3>รายละเอียดจากผู้ใช้</h3><pre class="prose">${esc(sections["user note"])}</pre></div>`);
  }

  let attHtml = "";
  if (atts.length > 0) {
    const items = atts
      .map((a) => {
        const href = `/a/${encodeURIComponent(a.key)}`;
        if (INLINE_IMAGE_MIMES.has(a.type)) {
          return (
            `<figure class="att-img">`
            + `<a href="${href}" target="_blank" rel="noopener"><img src="${href}" alt="${esc(a.name)}" loading="lazy"></a>`
            + `<figcaption><a href="${href}" target="_blank" rel="noopener">${esc(a.name)}</a> (${esc(formatSize(a.size))})</figcaption>`
            + `</figure>`
          );
        }
        return (
          `<div class="att-file">`
          + `<a href="${href}" download="${esc(a.name)}">📄 ${esc(a.name)}</a>`
          + `<span class="muted"> (${esc(formatSize(a.size))})</span>`
          + `</div>`
        );
      })
      .join("");
    attHtml = `<div class="card"><h3>ไฟล์แนบ (${atts.length})</h3><div class="att-grid">${items}</div></div>`;
  }

  const alerts: string[] = [];
  if (sections["quick check hints"]) {
    alerts.push(`<div class="card warn"><h3>จุดที่ระบบช่วยเช็กตรวจพบ</h3><pre class="prose">${esc(sections["quick check hints"])}</pre></div>`);
  }
  if (sections["conflicts"] && sections["conflicts"] !== "none found") {
    alerts.push(`<div class="card err"><h3>Conflicts ที่ตรวจพบ</h3><pre class="prose">${esc(sections["conflicts"])}</pre></div>`);
  }

  const html = `<!doctype html>
<meta charset="utf-8">
<title>Report ${esc(id)} - ThaiW3Setup</title>
<style>
  body { font: 14px/1.5 system-ui, -apple-system, sans-serif; margin: 20px auto; max-width: 1080px; padding: 0 16px; color: #1c1c1c; background: #fafafa; }
  .topbar { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin-bottom: 14px; }
  .topbar h1 { margin: 0; font-size: 20px; }
  .spacer { flex: 1; }
  .btn { display: inline-block; padding: 6px 12px; border-radius: 6px; border: 1px solid #ccc; background: #fff; color: #1c1c1c; text-decoration: none; cursor: pointer; font: inherit; }
  .btn:hover { background: #f0f0f0; }
  .pills { display: flex; flex-wrap: wrap; gap: 8px 14px; align-items: center; padding: 10px 12px; background: #fff; border: 1px solid #ddd; border-radius: 8px; margin-bottom: 14px; }
  .cat { padding: 2px 9px; border-radius: 999px; background: #e8f0fe; color: #1a5fb4; font-weight: 600; font-size: 13px; }
  .card { background: #fff; border: 1px solid #ddd; border-radius: 8px; padding: 12px 14px; margin-bottom: 12px; }
  .card.primary { border-left: 4px solid #1a5fb4; }
  .card.warn { background: #fff9e6; border-color: #f0c36d; }
  .card.err { background: #fff4f4; border-color: #f1a7a7; }
  .card h3 { margin: 0 0 8px; font-size: 15px; }
  pre.prose { margin: 0; white-space: pre-wrap; word-break: break-word; font: 14px/1.55 system-ui, -apple-system, sans-serif; }
  pre.raw { margin: 0; padding: 12px; background: #1e1e1e; color: #f1f1f1; border-radius: 6px; overflow: auto; font: 12.5px/1.45 ui-monospace, Consolas, monospace; max-height: 70vh; }
  .att-grid { display: flex; flex-wrap: wrap; gap: 12px; align-items: flex-start; }
  .att-img { margin: 0; border: 1px solid #e0e0e0; border-radius: 6px; padding: 8px; background: #fafafa; max-width: 300px; }
  .att-img img { display: block; max-width: 280px; max-height: 220px; object-fit: contain; border-radius: 4px; background: #111; }
  .att-img figcaption { margin-top: 6px; font-size: 12.5px; word-break: break-all; }
  .att-file { padding: 8px 12px; border: 1px solid #ddd; border-radius: 6px; background: #fafafa; }
  .muted { color: #777; }
</style>
<div class="topbar">
  <a class="btn" href="/">← กลับหน้ารายการ</a>
  <h1>รายงาน <code>${esc(id)}</code></h1>
  <span class="spacer"></span>
  <button class="btn" id="copyBtn" type="button">คัดลอกรายงานทั้งหมด</button>
  <a class="btn" href="${rawUrl}">เปิดข้อความดิบ (Raw)</a>
</div>
<div class="pills">${metaPills.join("")}</div>
${contactCard}
${userCards.join("\n")}
${attHtml}
${alerts.join("\n")}
<div class="card">
  <h3>รายงานเต็ม (ข้อมูลเครื่องและบันทึกการติดตั้ง)</h3>
  <pre class="raw" id="rawText">${esc(reportText)}</pre>
</div>
<script>
document.getElementById("copyBtn").addEventListener("click", async () => {
  const btn = document.getElementById("copyBtn");
  try {
    await navigator.clipboard.writeText(document.getElementById("rawText").textContent);
    btn.textContent = "คัดลอกแล้ว ✔";
    setTimeout(() => (btn.textContent = "คัดลอกรายงานทั้งหมด"), 1800);
  } catch {
    btn.textContent = "คัดลอกไม่สำเร็จ";
  }
});
</script>`;
  return new Response(html, {
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "x-content-type-options": "nosniff",
    },
  });
}

async function serveAttachment(env: Env, key: string): Promise<Response> {
  if (!key.startsWith(ATT_PREFIX) || key.includes("..")) {
    return text("not found", 404);
  }
  const obj = await env.REPORTS.get(key);
  if (!obj) {
    return text("not found", 404);
  }
  const contentType = obj.httpMetadata?.contentType ?? "application/octet-stream";
  const fileName = sanitizeFilename(obj.customMetadata?.name ?? key.split("/").pop() ?? "attachment", "attachment");
  const headers = new Headers({
    "content-type": contentType,
    "cache-control": "no-store",
    "x-content-type-options": "nosniff",
    "content-security-policy": "default-src 'none'; sandbox",
  });
  if (!INLINE_IMAGE_MIMES.has(contentType)) {
    headers.set("content-disposition", `attachment; filename="${fileName}"`);
  }
  return new Response(obj.body, { headers });
}

function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function text(body: string, status = 200): Response {
  return new Response(body, { status, headers: { "content-type": "text/plain; charset=utf-8" } });
}

function json(body: unknown, status = 200): Response {
  return Response.json(body, { status });
}
