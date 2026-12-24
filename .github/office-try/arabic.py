#!/usr/bin/env python3
"""Writes small Arabic documents in the way Microsoft Office marks them up: arabic.py FOLDER"""
import sys
import zipfile
from pathlib import Path

W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
RELS = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
PKG = 'http://schemas.openxmlformats.org/package/2006'


def types(parts):
    rows = ''.join(f'<Override PartName="{name}" ContentType="{kind}"/>' for name, kind in parts)
    return (f'{HEAD}<Types xmlns="{PKG}/content-types"><Default Extension="rels" '
            f'ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            f'<Default Extension="xml" ContentType="application/xml"/>{rows}</Types>')


def rels(rows):
    items = ''.join(f'<Relationship Id="{i}" Type="{RELS}/{kind}" Target="{target}"/>' for i, kind, target in rows)
    return f'{HEAD}<Relationships xmlns="{PKG}/relationships">{items}</Relationships>'


def run(text, ltr=False, bold=False, color=None, size=None):
    rpr = '<w:rFonts w:ascii="Arial" w:hAnsi="Arial" w:cs="Arial"/>'
    if bold:
        rpr += '<w:b/><w:bCs/>'
    if color:
        rpr += f'<w:color w:val="{color}"/>'
    if size:
        rpr += f'<w:sz w:val="{size}"/><w:szCs w:val="{size}"/>'
    if not ltr:
        rpr += '<w:rtl/><w:lang w:bidi="ar-EG"/>'
    return f'<w:r><w:rPr>{rpr}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>'


def para(*runs, props=''):
    return f'<w:p><w:pPr>{props}<w:bidi/></w:pPr>{"".join(runs)}</w:p>'


def docx(path):
    cell = lambda t: f'<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{para(run(t))}</w:tc>'
    row = lambda *c: f'<w:tr>{"".join(map(cell, c))}</w:tr>'
    border = ''.join(f'<w:{s} w:val="single" w:sz="4" w:space="0" w:color="444444"/>'
                     for s in ('top', 'left', 'bottom', 'right', 'insideH', 'insideV'))
    table = (f'<w:tbl><w:tblPr><w:bidiVisual/><w:tblW w:w="9000" w:type="dxa"/><w:tblBorders>{border}</w:tblBorders></w:tblPr>'
             f'<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>'
             + row('الاسم', 'المدينة', 'المبلغ') + row('أحمد', 'القاهرة', '١٬٢٥٠') + row('سارة', 'الإسكندرية', '980.50') + '</w:tbl>')
    num = '<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>'
    track = ('<w:ins w:id="1" w:author="Tester" w:date="2026-01-05T10:00:00Z">' + run('نص مضاف') + '</w:ins>'
             '<w:del w:id="2" w:author="Tester" w:date="2026-01-05T10:01:00Z">'
             + run(' نص محذوف').replace('w:t>', 'w:delText>').replace('<w:t ', '<w:delText ') + '</w:del>')
    body = [
        para(run('تقرير الربع الأول', bold=True, color='1F4E79', size=36), props='<w:jc w:val="center"/>'),
        para(run('هذا نص تجريبي لاختبار اتجاه الكتابة من اليمين إلى اليسار، ويحتوي على كلمات إنجليزية مثل '),
             run('Microsoft Word 2019', ltr=True), run(' وأرقام مثل 2026 و ١٢٣٤ وعلامات (بين قوسين) ونسبة 45%.')),
        para(run('بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ — كلام فيه تشكيل كامل، والكلمة الملونة: '),
             run('مست', color='C00000'), run('قبل', color='0070C0'), run(' تبقى متصلة.')),
        para(run('هذه فقرة مضبوطة من الجهتين حتى يظهر توزيع المسافات بين الكلمات في أكثر من سطر واحد، '
                 'ولذلك نكتب هنا كلاما طويلا يكفي لثلاثة أسطر على الأقل، مع التأكد من أن آخر سطر يبقى محاذيا إلى '
                 'اليمين كما يفعل برنامج وورد عادة عند ضبط الفقرة على الجهتين.'), props='<w:jc w:val="both"/>'),
        para(run('البند الأول'), props=num), para(run('البند الثاني'), props=num), para(run('البند الثالث'), props=num),
        table, para(track),
        '<w:p><w:r><w:t>A left to right paragraph with one Arabic word: </w:t></w:r>' + run('مرحبا') + '<w:r><w:t> in it.</w:t></w:r></w:p>',
    ]
    sect = ('<w:sectPr><w:headerReference w:type="default" r:id="rId3"/><w:pgSz w:w="11906" w:h="16838"/>'
            '<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/><w:bidi/></w:sectPr>')
    main = 'application/vnd.openxmlformats-officedocument.wordprocessingml.'
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', types([('/word/document.xml', main + 'document.main+xml'), ('/word/styles.xml', main + 'styles+xml'),
                                                 ('/word/numbering.xml', main + 'numbering+xml'), ('/word/header1.xml', main + 'header+xml')]))
        z.writestr('_rels/.rels', rels([('rId1', 'officeDocument', 'word/document.xml')]))
        z.writestr('word/_rels/document.xml.rels', rels([('rId1', 'styles', 'styles.xml'), ('rId2', 'numbering', 'numbering.xml'), ('rId3', 'header', 'header1.xml')]))
        z.writestr('word/document.xml', f'{HEAD}<w:document {W}><w:body>{"".join(body)}{sect}</w:body></w:document>')
        z.writestr('word/header1.xml', f'{HEAD}<w:hdr {W}>{para(run("رأس الصفحة"))}</w:hdr>')
        z.writestr('word/styles.xml', f'{HEAD}<w:styles {W}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Arial"/>'
                   '<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>'
                   '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>')
        z.writestr('word/numbering.xml', f'{HEAD}<w:numbering {W}><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="singleLevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/>'
                   '<w:numFmt w:val="decimal"/><w:lvlText w:val="%1."/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum>'
                   '<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>')


def xlsx(path):
    s = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
    text = lambda ref, t, style=0: f'<c r="{ref}" t="inlineStr" s="{style}"><is><t>{t}</t></is></c>'
    rows = [('القاهرة', 1250, 980), ('الإسكندرية', 830, 1100), ('أسوان — Aswan 2026', 410, 395)]
    data = f'<row r="1">{text("A1", "المدينة", 1)}{text("B1", "يناير", 1)}{text("C1", "فبراير", 1)}{text("D1", "الإجمالي", 1)}</row>'
    for i, (name, a, b) in enumerate(rows, 2):
        data += f'<row r="{i}">{text(f"A{i}", name)}<c r="B{i}"><v>{a}</v></c><c r="C{i}"><v>{b}</v></c><c r="D{i}"><f>SUM(B{i}:C{i})</f><v>{a + b}</v></c></row>'
    data += f'<row r="6">{text("A6", "نص طويل يلتف داخل الخلية على أكثر من سطر حتى نرى ترتيب الأسطر", 2)}<c r="D6"><f>SUM(D2:D4)</f><v>4965</v></c></row>'
    main = 'application/vnd.openxmlformats-officedocument.spreadsheetml.'
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as z:
        z.writestr('[Content_Types].xml', types([('/xl/workbook.xml', main + 'sheet.main+xml'), ('/xl/worksheets/sheet1.xml', main + 'worksheet+xml'), ('/xl/styles.xml', main + 'styles+xml')]))
        z.writestr('_rels/.rels', rels([('rId1', 'officeDocument', 'xl/workbook.xml')]))
        z.writestr('xl/_rels/workbook.xml.rels', rels([('rId1', 'worksheet', 'worksheets/sheet1.xml'), ('rId2', 'styles', 'styles.xml')]))
        z.writestr('xl/workbook.xml', f'{HEAD}<workbook xmlns="{s}" xmlns:r="{RELS}"><sheets><sheet name="المبيعات" sheetId="1" r:id="rId1"/></sheets></workbook>')
        z.writestr('xl/styles.xml', f'{HEAD}<styleSheet xmlns="{s}"><fonts count="2"><font><sz val="11"/><name val="Arial"/></font><font><b/><sz val="12"/><name val="Arial"/></font></fonts>'
                   '<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFDDEBF7"/></patternFill></fill></fills>'
                   '<borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="3"><xf fontId="0" fillId="0" borderId="0"/><xf fontId="1" fillId="2" borderId="0" applyFont="1" applyFill="1"/>'
                   '<xf fontId="0" fillId="0" borderId="0" applyAlignment="1"><alignment wrapText="1" readingOrder="2"/></xf></cellXfs></styleSheet>')
        z.writestr('xl/worksheets/sheet1.xml', f'{HEAD}<worksheet xmlns="{s}"><sheetViews><sheetView rightToLeft="1" workbookViewId="0"/></sheetViews>'
                   f'<cols><col min="1" max="1" width="26" customWidth="1"/></cols><sheetData>{data}</sheetData></worksheet>')


if __name__ == '__main__':
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    docx(out / 'arabic.docx')
    xlsx(out / 'arabic.xlsx')
