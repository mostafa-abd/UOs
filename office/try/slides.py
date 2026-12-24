import sys
from pptx import Presentation
from pptx.util import Inches, Pt
from pptx.enum.text import PP_ALIGN
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE

def rtl(frame):
    for p in frame.paragraphs:
        p.alignment = PP_ALIGN.RIGHT
        p._p.get_or_add_pPr().set('rtl', '1')
        # PowerPoint decides by the language of the text on which side a full stop goes.
        for r in p.runs:
            r._r.get_or_add_rPr().set('lang', 'ar-EG')

deck = Presentation()
s = deck.slides.add_slide(deck.slide_layouts[1])
s.shapes.title.text = 'خطة المشروع لعام 2026'
s.placeholders[1].text = 'الهدف الأول: زيادة المبيعات بنسبة 20%\nالهدف الثاني: دعم Windows و Linux\nنص مُشَكَّل بالكامل'
rtl(s.shapes.title.text_frame); rtl(s.placeholders[1].text_frame)
s.notes_slide.notes_text_frame.text = 'ملاحظات المتحدث'
s = deck.slides.add_slide(deck.slide_layouts[5])
s.shapes.title.text = 'المبيعات (جدول ورسم)'
rtl(s.shapes.title.text_frame)
t = s.shapes.add_table(3, 3, Inches(0.5), Inches(1.6), Inches(4), Inches(1.5)).table
t._tbl.tblPr.set('rtl', '1')
for r, row in enumerate([('المدينة', 'يناير', 'فبراير'), ('القاهرة', '1250', '980'), ('أسوان', '410', '395')]):
    for c, v in enumerate(row):
        t.cell(r, c).text = v; rtl(t.cell(r, c).text_frame)
d = CategoryChartData(); d.categories = ['القاهرة', 'أسوان']; d.add_series('يناير', (1250, 410)); d.add_series('فبراير', (980, 395))
s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED, Inches(5), Inches(1.6), Inches(4.5), Inches(4), d)
deck.save(sys.argv[1])
