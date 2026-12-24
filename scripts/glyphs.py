"""Writes crates/cli/font/inter.txt, the outlines of the letters that pictures use, and marks.txt
beside it: which letter and mark make which letter. Latin, Greek and Cyrillic, as Inter has them.
Needs fontTools and Inter[opsz,wght].ttf from https://github.com/google/fonts/tree/main/ofl/inter
Each line: weight, code point in hex, advance, outline. Units are 1/1000 of the letter size, y down."""
import os
import sys
import unicodedata
from fontTools.pens.basePen import BasePen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

WANTED = [*range(0x20, 0x7F), *range(0xA0, 0x180), *range(0x1A0, 0x1A2), *range(0x1AF, 0x1B1), *range(0x218, 0x21C),
          *range(0x386, 0x3CF), *range(0x400, 0x460), 0x490, 0x491, *range(0x1EA0, 0x1EFA)] + [ord(c) for c in 'αβγδελμπστωΔΩ–—‘’“”•…−×≤≥→′″₂₃⁻¹⚠'] + [0xFFFD]


class Pen(BasePen):
    def __init__(self, glyphs, scale):
        super().__init__(glyphs)
        self.out, self.k = [], scale

    def p(self, *points):
        return ' '.join(f'{round(x * self.k)} {round(-y * self.k)}' for x, y in points)

    def _moveTo(self, a): self.out.append(f'M{self.p(a)}')
    def _lineTo(self, a): self.out.append(f'L{self.p(a)}')
    def _qCurveToOne(self, a, b): self.out.append(f'Q{self.p(a, b)}')
    def _curveToOne(self, a, b, c): self.out.append(f'C{self.p(a, b, c)}')
    def _closePath(self): self.out.append('Z')


lines = []
for weight in (400, 600):
    font = instantiateVariableFont(TTFont(sys.argv[1]), {'opsz': 14, 'wght': weight})
    glyphs, cmap, k = font.getGlyphSet(), font.getBestCmap(), 1000 / font['head'].unitsPerEm
    for c in sorted(set(WANTED)):
        if c in cmap:
            pen = Pen(glyphs, k)
            glyphs[cmap[c]].draw(pen)
            lines.append(f'{weight} {c:x} {round(glyphs[cmap[c]].width * k)} {"".join(pen.out)}')
open(sys.argv[2], 'w').write('\n'.join(lines) + '\n')
drawn = sorted({int(line.split(' ')[1], 16) for line in lines})
parts = [(c, unicodedata.decomposition(chr(c)).split()) for c in drawn]
marks = [f'{c:x} {int(p[0], 16):x} {int(p[1], 16):x}' for c, p in parts if len(p) == 2 and p[0][0] != '<' and unicodedata.combining(chr(int(p[1], 16)))]
open(os.path.join(os.path.dirname(sys.argv[2]), 'marks.txt'), 'w').write('\n'.join(marks) + '\n')
print(len(lines), 'outlines,', len(marks), 'letters with a mark')
