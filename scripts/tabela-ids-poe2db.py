"""Monta assets/ids-poe2db.json: id interno do jogo -> {en, pt}, a partir do poe2db.

Uso (uma vez, fora do app): python scripts/tabela-ids-poe2db.py <pasta-cache> <saida.json> [pasta-builds]
Com [pasta-builds], os notáveis citados nas builds que não estão na lista do poe2db (os do início
de cada classe, como Nimble Hands) são procurados pela página de cada um.
As páginas baixadas ficam na pasta de cache, para poder retomar sem baixar de novo.
"""
import gzip, html, json, os, re, sys, time, urllib.request
from concurrent.futures import ThreadPoolExecutor

CACHE, SAIDA = sys.argv[1], sys.argv[2]
os.makedirs(CACHE, exist_ok=True)
UA = {"User-Agent": "Mozilla/5.0 (poe2-build tabela offline)", "Accept-Encoding": "gzip"}


def baixar(caminho):
    arq = os.path.join(CACHE, re.sub(r"[^A-Za-z0-9_.-]", "_", caminho) + ".html")
    if os.path.exists(arq) and os.path.getsize(arq) > 0:
        return open(arq, encoding="utf-8").read()
    for tentativa in range(4):
        try:
            req = urllib.request.Request("https://poe2db.tw/" + caminho, headers=UA)
            with urllib.request.urlopen(req, timeout=60) as r:
                dado = r.read()
                if r.headers.get("Content-Encoding") == "gzip":
                    dado = gzip.decompress(dado)
            txt = dado.decode("utf-8")
            open(arq, "w", encoding="utf-8").write(txt)
            time.sleep(0.25)
            return txt
        except Exception as e:  # noqa
            print("falhou", caminho, e, file=sys.stderr)
            time.sleep(3 * (tentativa + 1))
    return ""


def links_gemas(s):
    return re.findall(r'href="([^"/]+)" data-hover2=', s)


def nomes_lista(s):
    """slug -> nome exibido, a partir de <a ... href="Slug">Nome</a> (lista PT ou EN)."""
    out = {}
    for slug, nome in re.findall(r'<a [^>]*href="(?:/(?:us|pt)/)?([^"/]+)">([^<]+)</a>', s):
        nome = html.unescape(nome).strip()
        if nome and slug not in out:
            out[slug] = nome
    return out


tabela = {"gemas": {}, "passivas": {}}

# ---- gemas
for lista in ["Skill_Gems", "Support_Gems", "Spirit_Gems"]:
    us = baixar("us/" + lista)
    pt = nomes_lista(baixar("pt/" + lista))
    en = nomes_lista(us)
    slugs = list(dict.fromkeys(links_gemas(us)))
    print(lista, len(slugs), file=sys.stderr)
    with ThreadPoolExecutor(4) as ex:  # 4 pedidos por vez, com pausa entre eles
        paginas = list(ex.map(lambda sl: baixar("us/" + sl), slugs))
    for slug, p in zip(slugs, paginas):
        ids = set(re.findall(r"Metadata/Items/Gems?/([A-Za-z0-9_]+)", p))
        nome_en = en.get(slug) or slug.replace("_", " ")
        for gid in ids:
            # a página da gema cita só a própria gema; se citar várias, guarda a que bate com o nome
            tabela["gemas"].setdefault(gid, {"en": nome_en, "pt": pt.get(slug, nome_en), "slug": slug})

# ---- notáveis e keystones
for lista in ["Notable", "Keystone"]:
    us = baixar("us/" + lista)
    pt = nomes_lista(baixar("pt/" + lista))
    slugs = list(dict.fromkeys(re.findall(r'<a href="/us/([^"]+)" data-hover="\?s=', us)))
    print(lista, len(slugs), file=sys.stderr)
    with ThreadPoolExecutor(4) as ex:
        paginas = list(ex.map(lambda sl: baixar("us/" + sl), slugs))
    for slug, p in zip(slugs, paginas):
        m = re.search(r'<div class="name">ID</div>\s*<div class="value">([^<]+)</div>', p)
        t = re.search(r"<title>([^<|]+)", p)
        if not m:
            continue
        nome_en = html.unescape(t.group(1)).split(" - PoE2DB")[0].strip() if t else slug.replace("_", " ")
        slug_simples = urllib.request.unquote(slug)
        tabela["passivas"].setdefault(m.group(1), {"en": nome_en, "pt": pt.get(slug, pt.get(slug_simples, nome_en)), "slug": slug_simples})

# notáveis do início de classe: não aparecem em us/Notable
if len(sys.argv) > 3:
    import glob
    conhecidos = {v["en"] for v in tabela["passivas"].values()}
    pt_not = nomes_lista(baixar("pt/Notable"))
    for arq in glob.glob(os.path.join(sys.argv[3], "*.json")):
        b = json.load(open(arq, encoding="utf-8"))
        for nome, ic in b.get("icones", {}).items():
            if ic.get("tipo") != "notavel" or nome in conhecidos:
                continue
            slug = nome.replace(" ", "_")
            p = baixar("us/" + slug)
            m = re.search(r'<div class="name">ID</div>\s*<div class="value">([^<]+)</div>', p)
            if m:
                t = re.search(r"<title>([^<]+)", baixar("pt/" + slug))
                pt = html.unescape(t.group(1)).split(" - PoE2DB")[0].strip() if t else nome
                tabela["passivas"].setdefault(m.group(1), {"en": nome, "pt": pt_not.get(slug, pt), "slug": slug})
                print("extra", nome, m.group(1), file=sys.stderr)

json.dump(tabela, open(SAIDA, "w", encoding="utf-8"), ensure_ascii=False, indent=0, sort_keys=True)
print("gemas", len(tabela["gemas"]), "passivas", len(tabela["passivas"]), file=sys.stderr)
