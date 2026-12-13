#!/usr/bin/env python3
"""Baixa (uma vez) os ícones usados pelas builds e salva como WebP pequeno.

Uso:
  python scripts/baixar-imagens.py              -> salva em assets/icons/ (usado ao compilar o app)
  python scripts/baixar-imagens.py --instalado  -> salva na pasta de dados do app instalado
  python scripts/baixar-imagens.py --forcar     -> baixa de novo mesmo o que já existe
  python scripts/baixar-imagens.py --destino X  -> pasta de saída personalizada

Lê o dicionário "icones" de todos os arquivos builds/*.json (e da pasta de builds do
usuário, se existir). Para cada nome:
  - "url": baixa direto;
  - tipo "no": procura o nome na página da ascendência da build no poe2db;
  - tipo "item"/"charm" com "pagina": primeira imagem /Basetypes/ da página;
  - demais: página https://poe2db.tw/us/<Nome_Com_Underscores>, ícone de habilidade
    (skillicons) ou, na falta dele, a imagem og:image.
Requer Python 3.9+ e Pillow (pip install pillow).
"""
import argparse
import io
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

try:
    from PIL import Image
except ImportError:
    sys.exit("Falta o Pillow. Rode:  python -m pip install pillow")

RAIZ = Path(__file__).resolve().parent.parent
APP_ID = "com.poe2build.app"
BASE = "https://poe2db.tw/us/"
UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) poe2-build-icons/1.0"
TAMANHO = {"gema": 64, "suporte": 64, "espirito": 64}  # resto: 48
_cache_paginas = {}


def slug(nome: str) -> str:
    s = nome.lower().replace("'", "").replace("’", "")
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")
    return s or "x"


def baixar(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read()


def pagina(nome_pagina: str) -> str:
    if nome_pagina in _cache_paginas:
        return _cache_paginas[nome_pagina]
    url = BASE + urllib.parse.quote(nome_pagina.replace(" ", "_").replace("'", ""), safe="_:%")
    try:
        html = baixar(url).decode("utf-8", "replace")
        time.sleep(0.4)  # educado com o servidor
    except Exception as e:  # noqa: BLE001
        print(f"   ! página {url}: {e}")
        html = ""
    _cache_paginas[nome_pagina] = html
    return html


def og_image(html: str):
    m = re.search(r'og:image" content="(https://[^"]+)"', html)
    return m.group(1) if m else None


def resolver(nome: str, info: dict, ascendencias: list):
    if info.get("url"):
        return info["url"]
    tipo = info.get("tipo", "")
    busca = info.get("busca", nome)
    if tipo == "no":
        for asc in ascendencias:
            html = pagina(asc)
            pat = (r'<img[^>]+src="(https://cdn\.poe2db\.tw/image/[^"]+passives/[^"]+\.webp)"[^>]*>.{0,600}?'
                   r'class="PassiveSkills"[^>]*>' + re.escape(busca) + r"\s*<")
            m = re.search(pat, html, re.S)
            if m:
                return m.group(1)
        # nó pequeno sem página própria: tenta a página do nome
    html = pagina(info.get("pagina", busca))
    if not html:
        return None
    if tipo in ("item", "charm") and info.get("pagina"):
        m = re.search(r'https://cdn\.poe2db\.tw/image/Art/2DItems/[^"]+/Basetypes/[^"]+\.webp', html)
        if m:
            return m.group(0)
        for u in re.findall(r'https://cdn\.poe2db\.tw/image/Art/2DItems/[^"]+\.webp', html):
            if not re.search(r"/(Uniques|Currency|Gems|Jewels)/", u, re.I):
                return u
    if tipo in ("gema", "suporte", "espirito", "keystone", "no"):
        achados = re.findall(r'https://cdn\.poe2db\.tw/image/art/2dart/skillicons/[^"\' ]+\.webp', html, re.I)
        if tipo == "keystone":
            achados = [a for a in achados if "keystone" in a.lower()] or achados
        if achados:
            return achados[0]
    return og_image(html)


def converter(dados: bytes, lado: int) -> bytes:
    img = Image.open(io.BytesIO(dados)).convert("RGBA")
    img.thumbnail((lado, lado), Image.LANCZOS)
    tela = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    tela.paste(img, ((lado - img.width) // 2, (lado - img.height) // 2), img)
    out = io.BytesIO()
    tela.save(out, "WEBP", quality=80, method=6)
    return out.getvalue()


def pastas_builds():
    pastas = [RAIZ / "builds"]
    appdata = os.environ.get("APPDATA")
    if appdata:
        pastas.append(Path(appdata) / APP_ID / "builds")
    return [p for p in pastas if p.is_dir()]


def main():
    ap = argparse.ArgumentParser(description="Baixa os ícones das builds para uso offline.")
    ap.add_argument("--forcar", action="store_true", help="baixa de novo os que já existem")
    ap.add_argument("--instalado", action="store_true", help="salva na pasta de dados do app instalado")
    ap.add_argument("--destino", help="pasta de saída")
    a = ap.parse_args()

    if a.destino:
        destino = Path(a.destino)
    elif a.instalado:
        destino = Path(os.environ["APPDATA"]) / APP_ID / "icons"
    else:
        destino = RAIZ / "assets" / "icons"
    destino.mkdir(parents=True, exist_ok=True)

    icones, ascs = {}, []
    for pasta in pastas_builds():
        for arq in sorted(pasta.glob("*.json")):
            try:
                b = json.loads(arq.read_text(encoding="utf-8"))
            except Exception as e:  # noqa: BLE001
                print(f"! {arq.name} inválido: {e}")
                continue
            if b.get("classe_ascendencia"):
                ascs.append(b["classe_ascendencia"])
            for nome, info in (b.get("icones") or {}).items():
                icones.setdefault(nome, info or {})
    ascs = list(dict.fromkeys(ascs))

    print(f"{len(icones)} ícones em {destino}")
    ok, pulados, falhas = 0, 0, []
    for nome, info in icones.items():
        arq = destino / (slug(nome) + ".webp")
        if arq.exists() and not a.forcar:
            pulados += 1
            continue
        url = resolver(nome, info, ascs)
        if not url:
            falhas.append(nome)
            print(f" x {nome}: imagem não encontrada")
            continue
        try:
            lado = TAMANHO.get(info.get("tipo", ""), 48)
            arq.write_bytes(converter(baixar(url), lado))
            ok += 1
            print(f" + {nome} -> {arq.name} ({lado}px)")
            time.sleep(0.2)
        except Exception as e:  # noqa: BLE001
            falhas.append(nome)
            print(f" x {nome}: {e}")

    print(f"\nBaixados: {ok} · já existiam: {pulados} · falharam: {len(falhas)}")
    if falhas:
        print("Sem imagem (o app mostra a inicial no lugar):", ", ".join(falhas))
        print('Dica: adicione "url" ou "pagina" no dicionário "icones" da build.')


if __name__ == "__main__":
    main()
