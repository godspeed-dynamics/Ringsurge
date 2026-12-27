#!/usr/bin/env python3
"""Draws Ringsurge's icon. icon.py > icon.svg;  icon.py --mark > mark.svg = without the plate, for the hub of the rings"""
import sys
from math import cos, sin, radians, tau
RED, DEEP, BONE, BLACK, PLATE = '#f53d49', '#8e1c26', '#d4c8c4', '#0d0b0c', '#1c191a'
C = 256
def at(deg, r): a = radians(deg - 90); return C + r * cos(a), C + r * sin(a)
def P(*v): return ' '.join(f'{x:.1f},{y:.1f}' for x, y in v)
def arc(a, b, r0, r1, fill):
    big = int(b - a > 180); (x0, y0), (x1, y1), (x2, y2), (x3, y3) = at(a, r1), at(b, r1), at(b, r0), at(a, r0)
    return f'<path fill="{fill}" d="M{x0:.1f} {y0:.1f}A{r1} {r1} 0 {big} 1 {x1:.1f} {y1:.1f}L{x2:.1f} {y2:.1f}A{r0} {r0} 0 {big} 0 {x3:.1f} {y3:.1f}Z"/>'
# tongues: direction, reach, half width in degrees
ARMS = [(20, 238, 17), (62, 176, 14), (97, 206, 15), (133, 240, 17), (176, 178, 15), (214, 214, 16), (251, 172, 12), (283, 238, 16), (325, 188, 16)]
def crown(grow):
    d = ''
    for i, (a, r, w) in enumerate(ARMS):
        n = ARMS[(i + 1) % len(ARMS)]; na = n[0] + (360 if n[0] < a else 0); mid = (a + w + na - n[2]) / 2; low = 150 + grow
        tip, v = at(a, r + grow * 1.6), at(mid, low); c1, c2 = at(a + w * 0.30, low + 8), at(na - n[2] * 0.30, low + 8)
        d += (f'M{tip[0]:.1f} {tip[1]:.1f}' if i == 0 else '') + f'Q{c1[0]:.1f} {c1[1]:.1f} {v[0]:.1f} {v[1]:.1f}'
        t = at(n[0], n[1] + grow * 1.6); d += f'Q{c2[0]:.1f} {c2[1]:.1f} {t[0]:.1f} {t[1]:.1f}'
    return d + 'Z'
o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs><radialGradient id="g" gradientUnits="userSpaceOnUse" cx="{C}" cy="{C}" r="236"><stop offset=".50" stop-color="{BONE}"/><stop offset=".60" stop-color="{RED}"/><stop offset="1" stop-color="{RED}"/></radialGradient><clipPath id="c"><path d="{crown(0)}"/></clipPath></defs>']
o.append(f'<path fill="{BLACK}" d="M64 8H504V448L448 504H8V64Z"/><path fill="none" stroke="{DEEP}" stroke-width="6" d="M65.500 11H501V446.500L446.500 501H11V65.500Z"/>')      # plate with cut corners, as on the desktop
o.append(f'<path fill="{BONE}" d="{crown(9 if '--mark' in sys.argv else 6)}"/><path fill="url(#g)" d="{crown(0)}"/><g clip-path="url(#c)">')
for a, b, r0, r1, f in [(8, 22, 172, 200, BLACK), (22, 32, 196, 214, DEEP), (88, 104, 158, 178, DEEP), (124, 135, 186, 214, BLACK), (135, 146, 160, 182, DEEP), (206, 220, 164, 188, BLACK), (274, 285, 190, 216, DEEP), (285, 297, 162, 186, BLACK), (318, 330, 154, 170, DEEP)]: o.append(arc(a, b, r0, r1, f) if '--mark' not in sys.argv else '')      # failing blocks; too fine for the hub
o.append('</g>')
for a, r, w, l in [(58, 220, 10, 24), (165, 214, 9, 22), (246, 212, 10, 24), (318, 222, 8, 18)]:      # drops
    (x0, y0), (x1, y1) = at(a, r - l), at(a, r + l); (nx, ny) = (cos(radians(a)), sin(radians(a)))
    o.append(f'<path fill="{BONE}" d="M{x0:.1f} {y0:.1f}L{x1 - nx * w:.1f} {y1 - ny * w:.1f}A{w} {w} 0 0 1 {x1 + nx * w:.1f} {y1 + ny * w:.1f}Z"/>')
o.append(f'<circle cx="{C}" cy="{C}" r="147" fill="{BLACK}"/>')
for a, b, f in [(-52, 38, RED), (43, 96, DEEP), (101, 170, RED), (175, 214, BONE), (219, 303, RED)]: o.append(arc(a, b, 106, 132, f))      # hub ring
for i, h in enumerate([82, 132, 60]):      # spectrum
    x = C - 62 + i * 44; o.append(f'<rect x="{x}" y="{C - h / 2:.0f}" width="36" height="{h}" fill="{RED}"/><rect x="{x}" y="{C - h / 2:.0f}" width="36" height="16" fill="{BONE}"/>')
# the picture slips: everything but the plate is drawn in bands, two of them out of place
plate, art = o[1], '\n'.join(o[2:]); bands = [(0, 152, 0), (152, 178, 22), (178, 330, 0), (330, 354, -26), (354, 512, 0)]
if '--mark' in sys.argv: plate = ''
o = [o[0], plate, '<defs>' + ''.join(f'<clipPath id="b{i}"><rect x="16" y="{a}" width="480" height="{b - a}"/></clipPath>' for i, (a, b, _) in enumerate(bands)) + f'<g id="art">{art}</g></defs>']
o += [f'<g clip-path="url(#b{i})"><use href="#art" x="{dx}"/></g>' for i, (_, _, dx) in enumerate(bands)]
print('\n'.join(o) + '</svg>')
