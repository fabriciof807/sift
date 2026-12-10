#!/usr/bin/env python3
"""Build a realistic messy Downloads folder for testing Sift end to end.

Everything is synthetic: no personal photos, no copyrighted music, no network.
Requires Pillow and ffmpeg.
"""

from __future__ import annotations

import math
import os
import random
import shutil
import subprocess
import textwrap
import zipfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "fixtures" / "messy_downloads"
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
FONT_BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(FONT_BOLD if bold else FONT, size)


def gradient(size: tuple[int, int], stops: list[tuple[float, tuple[int, int, int]]]) -> Image.Image:
    width, height = size
    image = Image.new("RGB", size)
    draw = ImageDraw.Draw(image)
    for y in range(height):
        t = y / max(1, height - 1)
        for index in range(len(stops) - 1):
            p0, c0 = stops[index]
            p1, c1 = stops[index + 1]
            if p0 <= t <= p1:
                local = (t - p0) / max(1e-6, p1 - p0)
                color = tuple(int(c0[i] + (c1[i] - c0[i]) * local) for i in range(3))
                draw.line([(0, y), (width, y)], fill=color)
                break
    return image


def sunset() -> Image.Image:
    width, height = 1600, 1067
    horizon = int(height * 0.62)
    image = gradient(
        (width, height),
        [
            (0.0, (18, 25, 47)),
            (0.3, (52, 46, 86)),
            (0.5, (118, 74, 108)),
            (0.62, (236, 132, 88)),
            (0.75, (247, 175, 108)),
            (1.0, (28, 51, 74)),
        ],
    )
    draw = ImageDraw.Draw(image, "RGBA")
    # sun and glow
    cx, cy, radius = int(width * 0.67), int(height * 0.54), 92
    for glow in range(9, 0, -1):
        alpha = int(14 * (10 - glow))
        draw.ellipse(
            [cx - radius * glow * 0.42, cy - radius * glow * 0.42, cx + radius * glow * 0.42, cy + radius * glow * 0.42],
            fill=(255, 190, 120, alpha),
        )
    draw.ellipse([cx - radius, cy - radius, cx + radius, cy + radius], fill=(255, 225, 170, 255))
    # clouds
    for i in range(14):
        y = int(height * (0.18 + i * 0.026))
        w = random.randint(120, 520)
        x = random.randint(-100, width)
        draw.rounded_rectangle(
            [x, y, x + w, y + random.randint(5, 15)],
            radius=8,
            fill=(255, 205, 190, random.randint(26, 70)),
        )
    # mountain layers
    layers = [
        (0.60, (44, 47, 66)),
        (0.635, (30, 32, 48)),
        (0.665, (20, 22, 36)),
    ]
    for index, (base, color) in enumerate(layers):
        points = [(0, height)]
        step = 90 + index * 30
        for x in range(0, width + step, step):
            wave = math.sin(x / (180 + index * 60) + index) * 55
            points.append((x, int(height * base + wave + random.randint(-14, 14))))
        points.append((width, height))
        draw.polygon(points, fill=color)
    # lake reflection
    draw.rectangle([0, horizon, width, height], fill=(24, 44, 66, 190))
    for i in range(120):
        y = horizon + random.randint(2, height - horizon - 4)
        length = random.randint(20, 260)
        x = random.randint(0, width - length)
        alpha = int(20 + (1 - (y - horizon) / (height - horizon)) * 90)
        tint = (255, 180, 120, alpha) if random.random() > 0.45 else (180, 210, 230, alpha // 2)
        draw.line([(x, y), (x + length, y)], fill=tint, width=random.choice([1, 1, 2]))
    # bright sun path on water
    for i in range(26):
        y = horizon + i * 13
        half = 12 + i * 3
        draw.line([(cx - half, y), (cx + half, y)], fill=(255, 210, 150, max(20, 110 - i * 4)), width=3)
    return image


def forest() -> Image.Image:
    width, height = 1400, 933
    image = gradient(
        (width, height),
        [
            (0.0, (196, 214, 176)),
            (0.35, (118, 156, 104)),
            (0.7, (44, 85, 58)),
            (1.0, (16, 38, 28)),
        ],
    )
    draw = ImageDraw.Draw(image, "RGBA")
    random.seed(7)
    for depth, color in enumerate(
        [(86, 122, 82, 255), (54, 94, 64, 255), (28, 62, 44, 255)]
    ):
        points = [(0, height)]
        ybase = height * (0.55 + depth * 0.1)
        for x in range(0, width + 80, 80):
            points.append((x, int(ybase + math.sin(x / (110 + depth * 40)) * 45 + random.randint(-12, 12))))
        points.append((width, height))
        draw.polygon(points, fill=color)
    for i in range(38):
        x = random.randint(0, width)
        base = height - random.randint(0, 140)
        height_tree = random.randint(180, 480)
        trunk = random.randint(3, 8)
        draw.rectangle([x, base - height_tree, x + trunk, base], fill=(34, 30, 22, 220))
        for layer in range(3):
            ly = base - height_tree + layer * height_tree * 0.2
            spread = 40 - layer * 9
            draw.polygon(
                [(x - spread, ly + 65), (x + spread + trunk, ly + 65), (x + trunk / 2, ly - 10)],
                fill=(32, 66, 44, 235),
            )
    # sun rays
    for i in range(9):
        x = int(width * (0.15 + i * 0.05))
        draw.polygon(
            [(x, 0), (x + 30, 0), (x + 230, height), (x + 150, height)],
            fill=(255, 245, 200, 14),
        )
    return image


def screenshot() -> Image.Image:
    width, height = 1440, 900
    image = Image.new("RGB", (width, height), (244, 239, 229))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([90, 70, width - 90, height - 70], radius=18, fill=(255, 253, 248), outline=(226, 218, 203), width=2)
    draw.rounded_rectangle([90, 70, width - 90, 122], radius=18, fill=(240, 234, 223))
    draw.rectangle([90, 105, width - 90, 122], fill=(240, 234, 223))
    for i, color in enumerate([(228, 87, 46), (227, 171, 85), (116, 197, 150)]):
        draw.ellipse([116 + i * 22, 88, 128 + i * 22, 100], fill=color)
    draw.text((220, 84), "Sift — Review", font=font(18, True), fill=(30, 27, 23))
    draw.rounded_rectangle([110, 140, 340, height - 90], radius=12, fill=(246, 241, 232))
    draw.text((134, 160), "ALL FILES", font=font(12, True), fill=(120, 110, 96))
    for i, label in enumerate(["All files", "Needs review", "Nature", "Finance", "Music"]):
        y = 195 + i * 44
        if i == 0:
            draw.rounded_rectangle([122, y - 9, 328, y + 27], radius=8, fill=(255, 253, 248))
        draw.ellipse([136, y + 3, 146, y + 13], fill=[(47, 111, 78), (154, 101, 18), (56, 130, 90), (180, 90, 40), (91, 75, 138)][i])
        draw.text((158, y), label, font=font(15), fill=(50, 45, 38))
    draw.text((372, 160), "Downloads", font=font(28, True), fill=(26, 23, 20))
    draw.text((372, 198), "14 files · analyzed 2 seconds ago", font=font(13), fill=(120, 110, 96))
    rows = [
        ("IMG_2048.jpg", "clouds_over_lake_sunset.jpg", "Nature", (47, 111, 78)),
        ("scan_0043.pdf", "acme_design_invoice_march.pdf", "Finance", (154, 101, 18)),
        ("track01.mp3", "2024_Neon Harbor_City Lights_Midnight Drive.mp3", "Music", (91, 75, 138)),
        ("notes_meeting.txt", "launch_planning_notes.txt", "Notes", (60, 100, 150)),
        ("VID_20240102.mp4", "sunrise_over_the_harbor.mp4", "Videos", (60, 120, 130)),
    ]
    for i, (old, new, category, color) in enumerate(rows):
        y = 240 + i * 92
        draw.rounded_rectangle([372, y, width - 118, y + 76], radius=11, fill=(255, 253, 248), outline=(234, 227, 215))
        draw.rounded_rectangle([392, y + 14, 440, y + 62], radius=8, fill=(235, 228, 216))
        draw.text((382 + 40, y + 22), old, font=font(11), fill=(150, 140, 124) if False else (120, 110, 96))
        draw.text((392, y + 46), old[:14], font=font(9), fill=(140, 130, 115))
        draw.text((460, y + 16), new, font=font(15, True), fill=(30, 27, 23))
        draw.text((460, y + 42), f"{category}/", font=font(11), fill=(130, 120, 104))
        draw.rounded_rectangle([width - 260, y + 24, width - 165, y + 52], radius=14, fill=(240, 235, 225))
        draw.text((width - 248, y + 31), category, font=font(11, True), fill=color)
    draw.text((372, height - 124), "12 selected · 2 skipped", font=font(13), fill=(110, 100, 86))
    draw.rounded_rectangle([width - 320, height - 140, width - 118, height - 102], radius=10, fill=(26, 23, 20))
    draw.text((width - 292, height - 128), "Move 12 files  →", font=font(14, True), fill=(246, 242, 234))
    return image


def receipt() -> Image.Image:
    width, height = 760, 1100
    image = Image.new("RGB", (width, height), (247, 243, 234))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([70, 50, width - 70, height - 60], radius=4, fill=(255, 254, 250), outline=(228, 220, 206))
    y = 110
    draw.text((110, y), "HARBOR COFFEE CO.", font=font(28, True), fill=(40, 36, 30))
    y += 44
    draw.text((110, y), "18 Dock Street · Portland, ME", font=font(14), fill=(100, 92, 80))
    y += 32
    draw.text((110, y), "2024-03-12  08:42", font=font(14), fill=(100, 92, 80))
    y += 46
    draw.line([(110, y), (width - 110, y)], fill=(210, 200, 186), width=2)
    y += 24
    items = [
        ("2 × Oat latte", "9.00"),
        ("1 × Blueberry scone", "4.25"),
        ("1 × Pour over", "5.50"),
        ("Subtotal", "18.75"),
        ("Tax", "1.41"),
    ]
    for label, price in items:
        draw.text((110, y), label, font=font(17), fill=(50, 46, 40))
        draw.text((width - 200, y), price, font=font(17), fill=(50, 46, 40))
        y += 38
    y += 8
    draw.line([(110, y), (width - 110, y)], fill=(210, 200, 186), width=2)
    y += 24
    draw.text((110, y), "TOTAL", font=font(22, True), fill=(30, 28, 24))
    draw.text((width - 220, y), "20.16", font=font(26, True), fill=(30, 28, 24))
    y += 58
    draw.text((110, y), "VISA **** 4412", font=font(15), fill=(100, 92, 80))
    y += 26
    draw.text((110, y), "Thank you — have a calm day.", font=font(14), fill=(120, 112, 100))
    barcode_y = height - 190
    for i in range(70):
        x = 150 + i * 6
        draw.rectangle([x, barcode_y, x + random.choice([1, 2, 3]), barcode_y + 82], fill=(35, 32, 28))
    image = image.rotate(-1.4, expand=True, fillcolor=(240, 235, 225))
    return image


def sunrise() -> Image.Image:
    width, height = 1280, 720
    image = gradient(
        (width, height),
        [
            (0.0, (30, 43, 74)),
            (0.45, (196, 105, 92)),
            (0.62, (247, 169, 103)),
            (0.64, (29, 54, 76)),
            (1.0, (12, 28, 40)),
        ],
    )
    draw = ImageDraw.Draw(image, "RGBA")
    cx, cy = int(width * 0.62), int(height * 0.55)
    for glow in range(7, 0, -1):
        draw.ellipse([cx - glow * 55, cy - glow * 55, cx + glow * 55, cy + glow * 55], fill=(255, 190, 120, 16))
    draw.ellipse([cx - 52, cy - 52, cx + 52, cy + 52], fill=(255, 228, 176, 255))
    draw.polygon([(0, 430), (160, 360), (300, 418), (450, 350), (620, 430), (760, 380), (900, 430), (0, 470)], fill=(26, 34, 48))
    draw.rectangle([0, 462, width, height], fill=(16, 36, 50, 235))
    for i in range(40):
        y = 470 + i * 6
        draw.line([(cx - 30 - i * 2, y), (cx + 30 + i * 2, y)], fill=(255, 190, 130, max(12, 80 - i * 2)), width=2)
    return image


def make_pdf(path: Path, title_lines: list[tuple[str, int, bool]], body: list[str], footer: str = "") -> None:
    """A small, valid PDF with real text streams (good enough for extraction)."""
    objects: list[bytes] = []

    def add(content: bytes) -> int:
        objects.append(content)
        return len(objects)

    catalog = add(b"<< /Type /Catalog /Pages 2 0 R >>")
    pages = add(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
    font_regular = add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    font_bold = add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>")

    stream_lines: list[str] = []
    y = 725
    for text, size, bold in title_lines:
        stream_lines.append(f"BT /{'F2' if bold else 'F1'} {size} Tf 72 {y} Td ({escape_pdf(text)}) Tj ET")
        y -= size + 14
    y -= 6
    for paragraph in body:
        for line in textwrap.wrap(paragraph, width=84) or [""]:
            stream_lines.append(f"BT /F1 11 Tf 72 {y} Td ({escape_pdf(line)}) Tj ET")
            y -= 16
            if y < 90:
                break
        y -= 8
    if footer:
        stream_lines.append(f"BT /F1 9 Tf 72 64 Td ({escape_pdf(footer)}) Tj ET")
    stream = "\n".join(stream_lines).encode("latin-1", "replace")
    content_obj = add(b"<< /Length " + str(len(stream)).encode() + b" >>\nstream\n" + stream + b"\nendstream")
    page = add(
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 {font_regular} 0 R /F2 {font_bold} 0 R >> >> /Contents {content_obj} 0 R >>".encode()
    )

    # Rebuild catalog/pages references with actual ids (stable here).
    objects[0] = f"<< /Type /Catalog /Pages {pages} 0 R >>".encode()
    objects[1] = f"<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>".encode()

    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = [0]
    for index, obj in enumerate(objects, start=1):
        offsets.append(len(out))
        out.extend(f"{index} 0 obj\n".encode())
        out.extend(obj)
        out.extend(b"\nendobj\n")
    xref_at = len(out)
    out.extend(f"xref\n0 {len(objects) + 1}\n".encode())
    out.extend(b"0000000000 65535 f \n")
    for offset in offsets[1:]:
        out.extend(f"{offset:010d} 00000 n \n".encode())
    out.extend(f"trailer\n<< /Size {len(objects) + 1} /Root {catalog} 0 R >>\nstartxref\n{xref_at}\n%%EOF\n".encode())
    path.write_bytes(out)


def escape_pdf(text: str) -> str:
    return text.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")


def make_docx(path: Path, title: str, paragraphs: list[str]) -> None:
    body = "".join(
        f"<w:p><w:r><w:t xml:space=\"preserve\">{escape_xml(p)}</w:t></w:r></w:p>" for p in paragraphs
    )
    document = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
        f"<w:body><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{escape_xml(title)}</w:t></w:r></w:p>{body}"
        "</w:body></w:document>"
    )
    core = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
        'xmlns:dc="http://purl.org/dc/elements/1.1/">'
        f"<dc:title>{escape_xml(title)}</dc:title><dc:creator>Sift fixture generator</dc:creator>"
        "</cp:coreProperties>"
    )
    content_types = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>'
        "</Types>"
    )
    rels = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>'
        "</Relationships>"
    )
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("[Content_Types].xml", content_types)
        archive.writestr("_rels/.rels", rels)
        archive.writestr("word/document.xml", document)
        archive.writestr("docProps/core.xml", core)


def escape_xml(text: str) -> str:
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def run(*args: str) -> None:
    result = subprocess.run(args, capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit(f"command failed: {' '.join(args)}\n{result.stderr[-2000:]}")


def make_audio(path: Path, seconds: int, tags: dict[str, str], cover: Path | None = None) -> None:
    args = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", f"sine=frequency=220:duration={seconds}"]
    if cover:
        args += ["-i", str(cover), "-map", "0:a", "-map", "1:v", "-c:v", "mjpeg", "-id3v2_version", "3", "-metadata:s:v", "title=Album cover"]
    args += ["-c:a", "libmp3lame", "-b:a", "128k"]
    for key, value in tags.items():
        args += ["-metadata", f"{key}={value}"]
    args.append(str(path))
    run(*args)


def main() -> None:
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    (OUT / "old_stuff").mkdir()
    covers = ROOT / "fixtures" / "generated"
    covers.mkdir(parents=True, exist_ok=True)
    random.seed(11)

    sunset_img = sunset()
    sunset_img.save(OUT / "IMG_2048.jpg", quality=90)
    forest_img = forest()
    forest_img.save(OUT / "IMG_2049.jpg", quality=90)
    screenshot().save(OUT / "Screenshot 2024-03-12 at 10.14.22.png")
    receipt().save(OUT / "receipt_scan.jpg", quality=88)
    sunrise().save(covers / "sunrise.png")
    portrait = gradient((900, 1200), [(0.0, (232, 214, 188)), (0.55, (168, 136, 108)), (1.0, (72, 60, 48))])
    pdraw = ImageDraw.Draw(portrait, "RGBA")
    pdraw.ellipse([260, 160, 640, 540], fill=(84, 66, 52, 235))
    pdraw.rounded_rectangle([210, 520, 690, 1100], radius=160, fill=(58, 48, 42, 240))
    portrait.save(OUT / "old_stuff" / "IMG_1001.jpg", quality=88)

    make_pdf(
        OUT / "scan_0043.pdf",
        [
            ("INVOICE", 26, True),
            ("Acme Design Studio · 44 Alder Lane, Portland ME", 10, False),
            ("Invoice #2024-0312 · Issued March 12, 2024", 10, False),
        ],
        [
            "Bill to: Harbor Coffee Co., 18 Dock Street, Portland ME.",
            "Design retainer for March 2024 — brand system, packaging layouts and production files. 12 hours at $200.00 per hour.",
            "Subtotal 2,400.00 USD. Tax 0.00 USD. Total due 2,400.00 USD.",
            "Payment due by March 30, 2024. Transfer to Acme Design Studio, account ending 8842. Thank you for your business.",
        ],
        "Acme Design Studio · acme-design.example · invoice 2024-0312",
    )
    make_pdf(
        OUT / "contract_draft_final_v3.pdf",
        [
            ("DESIGN SERVICES AGREEMENT", 18, True),
            ("This Agreement is made on February 2, 2024", 10, False),
        ],
        [
            "BETWEEN: Acme Design Studio of Portland, Maine (the Designer) AND Harbor Coffee Company of Portland, Maine (the Client).",
            "1. SERVICES. The Designer will provide brand identity, packaging and art direction services as described in Schedule A.",
            "2. FEES. The Client will pay a fixed fee of 18,000 USD in three installments. Invoices are due within 30 days.",
            "3. INTELLECTUAL PROPERTY. Upon full payment, the Client receives ownership of final deliverables. The Designer retains portfolio rights.",
            "4. TERMINATION. Either party may terminate with 14 days written notice. Work completed to date remains billable.",
        ],
        "Draft v3 · reviewed by counsel · confidential",
    )
    make_docx(
        OUT / "document(1).docx",
        "Q3 Product Roadmap",
        [
            "Q3 Product Roadmap — internal draft",
            "Goal: ship the collaborative review flow before the September customer summit.",
            "Milestones: July — research synthesis and prototype; August — private beta with five design partners; September — public launch and pricing page.",
            "Open questions: do we gate comments behind the team plan? How do we handle guest reviewers without accounts?",
            "Owner: Priya Raman, Product. Contributors: Marco Silva (Design), Dana Okafor (Engineering).",
        ],
    )

    (OUT / "notes_meeting.txt").write_text(
        """Launch planning — Tuesday sync
Attendees: Priya, Marco, Dana, June

Decisions
- Launch date stays September 18.
- Pricing page copy is due Friday; Marco owns the hero illustration.
- Dana will finish the export bug before the beta invites go out.

Open questions
- Do we need a separate onboarding email for invited guests?
- Can support handle the extra volume in launch week?

Next steps
1. Priya to share the final launch checklist.
2. June to book the customer webinar.
3. Everyone: review the beta feedback doc by Monday.
""",
        encoding="utf-8",
    )
    (OUT / "project_ideas.md").write_text(
        """# Ideas worth keeping

## Calm software
Tools should feel like a quiet desk, not a slot machine. Fewer badges, fewer counters.

## Local-first
The most private data is the data that never leaves the laptop. Sync is a feature, not a default.

## Naming
A good filename is a tiny abstract: who, what, when, where. It should survive a move to another app.

## Reading list
- The Design of Everyday Things
- A Pattern Language
- Thinking in Systems
""",
        encoding="utf-8",
    )
    (OUT / "dataset_export.csv").write_text(
        "date,campaign,signups,conversion\n"
        "2024-01-01,winter_launch,412,0.041\n"
        "2024-02-01,winter_launch,388,0.039\n"
        "2024-03-01,spring_beta,905,0.052\n"
        "2024-04-01,spring_beta,1102,0.058\n",
        encoding="utf-8",
    )

    cover = gradient((600, 600), [(0.0, (25, 22, 48)), (0.55, (72, 44, 92)), (1.0, (228, 87, 46))])
    cdraw = ImageDraw.Draw(cover)
    cdraw.ellipse([330, 120, 470, 260], fill=(255, 190, 130))
    for i in range(7):
        cdraw.line([(0, 380 + i * 34), (600, 320 + i * 34)], fill=(255, 210, 170, 60), width=3)
    cover_path = covers / "city_lights_cover.jpg"
    cover.save(cover_path, quality=88)

    make_audio(
        OUT / "track01.mp3",
        5,
        {
            "title": "Midnight Drive",
            "artist": "Neon Harbor",
            "album": "City Lights",
            "date": "2024",
            "genre": "Synthwave",
            "track": "3",
        },
        cover_path,
    )
    make_audio(
        OUT / "podcast_ep12.mp3",
        4,
        {
            "title": "Episode 12: Designing Calm Software",
            "artist": "Quiet Signals",
            "album": "Quiet Signals Podcast",
            "date": "2023",
            "genre": "Podcast",
        },
    )
    make_audio(OUT / "Paper Planes - The Attic.mp3", 3, {})

    video_source = covers / "sunrise.png"
    run(
        "ffmpeg", "-y", "-hide_banner", "-loglevel", "error",
        "-loop", "1", "-i", str(video_source), "-t", "4",
        "-vf", "scale=1280:720,format=yuv420p", "-r", "24",
        "-c:v", "libx264", "-preset", "veryfast", "-crf", "26",
        "-metadata", "title=Sunrise over the harbor",
        "-metadata", "artist=Personal",
        "-metadata", "date=2024",
        "-metadata", "creation_time=2024-01-02T11:33:55Z",
        str(OUT / "VID_20240102_113355.mp4"),
    )

    with zipfile.ZipFile(OUT / "archive (1).zip", "w", zipfile.ZIP_DEFLATED) as archive:
        archive.writestr("readme.txt", "Old project archive. Safe to delete after review.\n")

    print(f"fixtures written to {OUT}")
    for path in sorted(OUT.rglob("*")):
        if path.is_file():
            print(f"  {path.relative_to(OUT)}  ({path.stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
