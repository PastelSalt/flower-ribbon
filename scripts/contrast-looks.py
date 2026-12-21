import re
def h2r(h): h=h.lstrip("#"); return tuple(int(h[i:i+2],16)/255 for i in (0,2,4))
def lum(c):
    f=lambda v: v/12.92 if v<=0.03928 else ((v+0.055)/1.055)**2.4
    r,g,b=map(f,c); return 0.2126*r+0.7152*g+0.0722*b
def ratio(a,b):
    la,lb=sorted((lum(h2r(a)),lum(h2r(b))),reverse=True); return (la+0.05)/(lb+0.05)
css=open(str(__import__("pathlib").Path(__file__).resolve().parents[1] / "apps/ribbon-app/ui/looks.css")).read()
def toks(sel_re):
    out={}
    for m in re.finditer(sel_re+r"[^{]*\{([^}]*)\}",css):
        for k,v in re.findall(r"--([\w-]+):\s*(#[0-9a-fA-F]{6})",m.group(1)): out[k]=v
    return out
base_light={"canvas":"#f7efdf","surface":"#fffdf8","surface-2":"#f8f0df","ink":"#2a1d15","muted":"#6b5848","gold-soft":"#fce8a6","gold-text":"#7a5410","gold":"#e8b84b","on-gold":"#2a1d15"}
base_dark={"canvas":"#1c1511","surface":"#291f19","surface-2":"#33261e","ink":"#f5ecd9","muted":"#b5a392","gold-soft":"#4a3a1c","gold-text":"#e8b84b","gold":"#e8b84b","on-gold":"#2a1d15"}
bad=[]
skins={"plain-light":(base_light,{}),"plain-dark":(base_dark,{}),"matcha":(base_light,toks(r'html\[data-skin="matcha"\]')),"strawberry":(base_light,toks(r'html\[data-skin="strawberry"\]')),"blueberry":(base_dark,toks(r'html\[data-skin="blueberry"\]'))}
for sk,(b,o) in skins.items():
    dark = sk in("plain-dark","blueberry")
    for acc in range(0,7):
        t=dict(b); t.update(o)
        if dark and sk=="blueberry": t["on-gold"]="#1c1511"
        if acc:
            sel=rf'html\[data-accent="{acc}"\]{r"\[data-theme=\"dark\"\]" if dark else ""}:not'
            t.update(toks(sel))
        elif dark: t["on-gold"]="#2a1d15"
        checks=[("ink/canvas",t["ink"],t["canvas"],7),("ink/surface",t["ink"],t["surface"],7),("muted/canvas",t["muted"],t["canvas"],4.5),("muted/surface",t["muted"],t["surface"],4.5),("muted/surface-2",t["muted"],t["surface-2"],4.5),
                ("gold-text/surface",t["gold-text"],t["surface"],4.5),("gold-text/canvas",t["gold-text"],t["canvas"],4.5),("gold-text/gold-soft",t["gold-text"],t["gold-soft"],4.5),("on-gold/gold",t["on-gold"],t["gold"],4.5)]
        for n,a,bb,mn in checks:
            r=ratio(a,bb)
            if r<mn: bad.append(f"{sk} accent{acc} {n} {r:.2f} < {mn}")
print("\n".join(bad) if bad else "all skin x accent combos pass"); print(len(bad))

