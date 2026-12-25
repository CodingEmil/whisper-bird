"""Zeichnet die Grafiken der README: docs/readme/hero.svg (bewegt) und bird.svg.
Aufruf: python scripts/readme-art.py. Die Bildschirmfotos macht `bun run shots`."""
import random, math
import os
OUT=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','docs','readme')+os.sep
C=dict(chrome='#142227',paper='#182930',paper2='#1F323A',paper3='#283D45',paper4='#324750',ink='#F1ECE3',ink2='#D2CDC2',muted='#A0B2B4',rule='#35474E',edge='#6A7E85',accent='#7FE0C7',accentink='#002826',wash='#1D4841',seal='#F6B070',sealink='#3A1E0E')
FD="'Segoe UI Variable Display','Segoe UI',Inter,system-ui,-apple-system,Helvetica,Arial,sans-serif"
FB="'Segoe UI Variable Text','Segoe UI',Inter,system-ui,-apple-system,Helvetica,Arial,sans-serif"
FM="'Cascadia Code','Cascadia Mono',ui-monospace,Consolas,Menlo,monospace"

def bird(p, open_=0.0, sing=False):
    """`sing`: Der Schnabel bekommt die Klassen, mit denen ihn der Hero bewegt."""
    a=open_*12
    up,low=(' class="beak up"',' class="beak low"') if sing else ('','')
    return f'''<defs>
<linearGradient id="{p}c" x1="96" y1="30" x2="173" y2="166" gradientUnits="userSpaceOnUse"><stop stop-color="#47CEC9"/><stop offset=".48" stop-color="#189BB4"/><stop offset="1" stop-color="#13618E"/></linearGradient>
<linearGradient id="{p}b" x1="141" y1="102" x2="157" y2="210" gradientUnits="userSpaceOnUse"><stop stop-color="#FBC782"/><stop offset=".5" stop-color="#EEA15B"/><stop offset="1" stop-color="#D57538"/></linearGradient>
<linearGradient id="{p}w" x1="79" y1="105" x2="105" y2="194" gradientUnits="userSpaceOnUse"><stop stop-color="#288FB4"/><stop offset="1" stop-color="#164968"/></linearGradient>
<linearGradient id="{p}k" x1="196" y1="62" x2="196" y2="83" gradientUnits="userSpaceOnUse"><stop stop-color="#88A5AE"/><stop offset=".48" stop-color="#4E7285"/><stop offset=".52" stop-color="#2D4B61"/></linearGradient>
</defs>
<path fill="#245D78" d="M62 169L97 195L36 225L19 220Z"/>
<path d="M98 201L93 224L105 228M93 224L86 227M123 201L118 224L131 227M118 224L111 228" fill="none" stroke="#AA6346" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>
<path{up} fill="url(#{p}k)" d="M173 62L246 74L173 72Z" transform="rotate({-a} 173 72)"/>
<path{low} fill="url(#{p}k)" d="M173 72L246 74L173 82Z" transform="rotate({a} 173 72)"/>
<path fill="url(#{p}c)" d="M34 197C43 158 63 114 87 86C85 70 89 50 104 38C120 27 143 27 160 35C177 43 183 60 177 77L169 92C179 108 177 134 164 158C146 193 124 213 99 211C73 211 49 198 34 197Z"/>
<path fill="url(#{p}b)" d="M169 89C179 107 177 133 164 158C146 193 124 213 99 211C87 211 76 207 67 202C91 187 108 166 120 141C130 118 145 100 169 89Z"/>
<path fill="#F8EDCF" d="M170 88C175 97 177 111 174 122C165 119 158 111 154 102C160 97 165 92 170 88Z"/>
<path fill="#D98A48" d="M114 71C128 78 143 78 156 73L163 85C150 97 135 99 122 91Z"/>
<path fill="#F6EDD8" d="M111 78L124 92L115 102C109 99 104 93 103 89Z"/>
<path fill="#5BDFCE" d="M92 95C72 124 56 157 42 190L34 197C44 157 66 116 86 91Z"/>
<path fill="url(#{p}w)" d="M123 99C105 90 85 108 69 131C53 154 42 177 34 197C65 193 94 174 114 148C128 129 134 111 123 99Z"/>
<path d="M122 110C110 135 88 157 61 179M119 129C105 151 86 166 69 175" fill="none" stroke="#6EC9CD" stroke-width="2" stroke-linecap="round" opacity=".35"/>
<path d="M104 46C119 35 142 35 155 42" fill="none" stroke="#A0E3D8" stroke-width="3" stroke-linecap="round" opacity=".55"/>
<circle fill="#102936" cx="155" cy="60" r="5.5"/><circle fill="#F7F2DE" cx="153.5" cy="58.5" r="1.4"/>'''

def keycap(x,y,label,w,h=44):
    return (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="{C["paper3"]}" stroke="{C["edge"]}"/>'
            f'<rect x="{x+1}" y="{y+h-5}" width="{w-2}" height="4" rx="2" fill="{C["paper"]}" opacity=".55"/>'
            f'<text x="{x+w/2}" y="{y+h/2+6}" text-anchor="middle" font-family="{FB}" font-size="17" font-weight="600" fill="{C["ink"]}">{label}</text>')

# ---------- hero: der Vogel singt, die Töne werden Text ----------
# Eine Schleife von LOOP Sekunden: singen, tippen, stehen lassen. Ohne Animation (reduzierte
# Bewegung, einfache Betrachter) steht das fertige Bild da: Alle Grundzustände sind der Endzustand.
LOOP=9
W,H=1280,500
BIRD=(44,176,1.12)                     # x, y, Maßstab
MOUTH=(BIRD[0]+246*BIRD[2]+16, BIRD[1]+74*BIRD[2])
CARD=(806,150,410,236)

def bars():
    """Kurz am Schnabel, voll in der Mitte, zum Textfeld hin wieder fein."""
    random.seed(11); n=38; out=[]
    x0=MOUTH[0]; step=(CARD[0]-22-x0)/n
    for i in range(n):
        p=(i+.5)/n
        env=math.sin(math.pi*p**.8)**1.1
        h=max(6,104*env*(.45+.55*abs(math.sin(i*1.1+.6)))*random.uniform(.75,1))
        mix=p                          # Aprikose am Schnabel, Seegrün am Text
        a=(246,176,112); b=(127,224,199)
        col='#%02X%02X%02X'%tuple(round(u+(v-u)*mix) for u,v in zip(a,b))
        out.append(f'<rect class="bar" style="animation-delay:{p*.5-(i%5)*.17:.2f}s" x="{x0+i*step:.1f}" y="{MOUTH[1]-h/2:.1f}" width="{step*.5:.1f}" height="{h:.1f}" rx="{step*.25:.1f}" fill="{col}"/>')
    return ''.join(out)

cx,cy,cw,ch=CARD
# Mit fester Breite, damit Abdeckung und Cursor in jeder Systemschrift passen.
lines=[('Hallo Jana,',105),('passt dir Donnerstag um zehn?',298),('Viele Grüße',113)]
typed=[]
for i,(line,width) in enumerate(lines):
    y=cy+104+i*36
    typed.append(f'<text x="{cx+28}" y="{y}" textLength="{width}" lengthAdjust="spacingAndGlyphs" font-family="{FB}" font-size="21" fill="{C["ink"]}">{line}</text>'
                 f'<rect class="cover c{i}" x="{cx+24}" y="{y-24}" width="{cw-48}" height="34" fill="{C["paper2"]}"/>')
s=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" role="img" aria-labelledby="t d">',
   '<title id="t">Whisper Bird</title><desc id="d">Sprechen statt tippen: Der Eisvogel singt eine Wellenform, die in einem Textfeld zu einer Nachricht wird.</desc>',
   f"""<style>
.bar{{transform-box:fill-box;transform-origin:center;animation:sing .9s ease-in-out infinite alternate}}
.beak{{transform-origin:173px 72px;animation:beak .45s ease-in-out infinite alternate}}
.up{{--a:-8deg}}.low{{--a:8deg}}
.cover{{transform-box:fill-box;transform-origin:right center;transform:scaleX(0)}}
.c0{{animation:c0 {LOOP}s steps(11,end) infinite}}.c1{{animation:c1 {LOOP}s steps(29,end) infinite}}.c2{{animation:c2 {LOOP}s steps(11,end) infinite}}
.caret{{animation:caret 1.1s steps(1,end) infinite}}
.end{{animation:end {LOOP}s steps(1,end) infinite}}
.done{{animation:done {LOOP}s ease-out infinite}}
@keyframes sing{{from{{transform:scaleY(.35)}}to{{transform:scaleY(1)}}}}
@keyframes beak{{from{{transform:none}}to{{transform:rotate(var(--a))}}}}
@keyframes c0{{0%,6%{{transform:scaleX(1)}}16%,100%{{transform:scaleX(0)}}}}
@keyframes c1{{0%,18%{{transform:scaleX(1)}}40%,100%{{transform:scaleX(0)}}}}
@keyframes c2{{0%,42%{{transform:scaleX(1)}}52%,100%{{transform:scaleX(0)}}}}
@keyframes caret{{0%{{opacity:1}}55%{{opacity:0}}}}
@keyframes end{{0%{{opacity:0}}52%{{opacity:1}}}}
@keyframes done{{0%,54%{{opacity:0;transform:translateY(6px)}}58%,97%{{opacity:1;transform:none}}100%{{opacity:0}}}}
@media (prefers-reduced-motion:reduce){{*{{animation:none!important}}}}
</style>""",
   f'<rect width="{W}" height="{H}" rx="24" fill="{C["paper"]}"/>',
   # Titel und Shortcut in einer Zeile
   f'<text x="60" y="98" font-family="{FD}" font-size="62" font-weight="600" letter-spacing="-1.6" fill="{C["ink"]}">Whisper Bird</text>',
   f'<text x="63" y="138" font-family="{FB}" font-size="23" fill="{C["ink2"]}">Sprechen statt tippen. In jeder App, auf deinem Rechner.</text>',
]
x=CARD[0];y=62
for lab,w in [('Strg',70),('Umschalt',112),('Leertaste',164)]:
    s.append(keycap(x,y,lab,w)); x+=w
    if lab!='Leertaste':
        s.append(f'<text x="{x+16}" y="{y+29}" text-anchor="middle" font-family="{FB}" font-size="19" fill="{C["muted"]}">+</text>'); x+=32
s+=[f'<g transform="translate({BIRD[0]} {BIRD[1]}) scale({BIRD[2]})">{bird("h",.35,True)}</g>',
    bars(),
    f'<rect x="{cx}" y="{cy}" width="{cw}" height="{ch}" rx="16" fill="{C["paper2"]}"/>',
    f'<path d="M{cx} {cy+54}h{cw}" stroke="{C["rule"]}"/>',
    f'<circle cx="{cx+28}" cy="{cy+27}" r="6" fill="{C["edge"]}"/><circle cx="{cx+48}" cy="{cy+27}" r="6" fill="{C["edge"]}"/><circle cx="{cx+68}" cy="{cy+27}" r="6" fill="{C["edge"]}"/>',
    f'<text x="{cx+92}" y="{cy+33}" font-family="{FB}" font-size="16" fill="{C["muted"]}">Neue Nachricht</text>',
    *typed,
    # Der Cursor steht erst am Ende, wenn alles getippt ist.
    f'<g class="end"><rect class="caret" x="{cx+148}" y="{cy+158}" width="2" height="24" fill="{C["accent"]}"/></g>',
    f'<g class="done"><rect x="{cx+cw-136}" y="{cy+ch-50}" width="118" height="32" rx="16" fill="{C["wash"]}"/>'
    f'<path d="M{cx+cw-121} {cy+ch-34}l5 5 9-10" fill="none" stroke="{C["accent"]}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>'
    f'<text x="{cx+cw-100}" y="{cy+ch-29}" font-family="{FB}" font-size="15" font-weight="600" fill="{C["accent"]}">Eingefügt</text></g>',
]
# Was zählt, unter dem Textfeld und der Welle
facts=[('Läuft lokal','kein Konto, keine Cloud nötig'),('Rund 100 Sprachen','mit Whisper, 25 mit Parakeet'),('Windows und macOS','kostenlos und quelloffen')]
fx=MOUTH[0]
for title,sub in facts:
    s.append(f'<text x="{fx}" y="440" font-family="{FB}" font-size="18" font-weight="600" fill="{C["ink"]}">{title}</text>'
             f'<text x="{fx}" y="464" font-family="{FB}" font-size="15" fill="{C["muted"]}">{sub}</text>')
    fx+=292
s.append('</svg>')
open(OUT+'hero.svg','w',encoding='utf8').write('\n'.join(s))

# ---------- small bird mark for headings ----------
open(OUT+'bird.svg','w',encoding='utf8').write(f'<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 256 256">{bird("m")}</svg>')
