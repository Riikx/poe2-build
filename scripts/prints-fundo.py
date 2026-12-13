"""Monta os prints do fundo do overlay (1.7.1): o overlay com Fundo 0%, 40% e 100% sobre uma cena escura
e uma clara.

uso: python scripts/prints-fundo.py <pasta-dos-png-do-teste> <pasta-de-saida> [print-escuro] [print-claro]

<pasta-dos-png-do-teste>: overlay-fundo-0.png, -40.png e -100.png que tests/atalhos-e2e.mjs grava com
fundo transparente (PNG com alfa, igual ao que a janela mostra por cima do jogo).
[print-escuro] e [print-claro]: prints do jogo (opcionais). Sem eles, o script gera duas cenas
de teste (pedra escura com brasas e areia clara ao sol), sem nenhuma arte do jogo.
"""
import random
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

LARG, ALT = 520, 600  # cada quadro


def ruido(w, h, escala, semente):
    r = random.Random(semente)
    peq = Image.new("L", (max(2, w // escala), max(2, h // escala)))
    peq.putdata([r.randrange(256) for _ in range(peq.width * peq.height)])
    return peq.resize((w, h), Image.BICUBIC).filter(ImageFilter.GaussianBlur(escala / 3))


def cena(clara, w, h):
    """Cena de teste: camadas de ruído coloridas (não é imagem do jogo)."""
    base = Image.merge("L", [ruido(w, h, 6, 1)]).point(lambda v: v)
    grossa = ruido(w, h, 60, 2)
    media = ruido(w, h, 18, 3)
    if clara:
        c1, c2 = (236, 214, 168), (184, 150, 98)  # areia ao sol
    else:
        c1, c2 = (58, 52, 60), (12, 10, 14)  # pedra escura
    mapa = Image.blend(Image.blend(grossa, media, 0.45), base, 0.2)
    img = Image.composite(Image.new("RGB", (w, h), c1), Image.new("RGB", (w, h), c2), mapa)
    d = ImageDraw.Draw(img)
    r = random.Random(7 if clara else 9)
    for _ in range(26):  # detalhes: pedras claras / brasas
        x, y, s = r.randrange(w), r.randrange(h), r.randrange(4, 22)
        cor = (250, 240, 215) if clara else (r.choice([230, 255]), r.randrange(90, 150), 30)
        d.ellipse((x, y, x + s, y + s // 2 + 2), fill=cor)
    return img.filter(ImageFilter.GaussianBlur(0.6))


def fundo(caminho, clara, w, h):
    if caminho:
        im = Image.open(caminho).convert("RGB")
        k = max(w / im.width, h / im.height)
        im = im.resize((round(im.width * k), round(im.height * k)))
        x, y = (im.width - w) // 2, (im.height - h) // 2
        return im.crop((x, y, x + w, y + h))
    return cena(clara, w, h)


def fonte(px):
    for f in ("C:/Windows/Fonts/segoeuib.ttf", "C:/Windows/Fonts/arialbd.ttf"):
        try:
            return ImageFont.truetype(f, px)
        except OSError:
            pass
    return ImageFont.load_default()


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    pasta, saida = Path(sys.argv[1]), Path(sys.argv[2])
    extras = sys.argv[3:5] + [None, None]
    saida.mkdir(parents=True, exist_ok=True)
    ovs = {v: Image.open(pasta / f"overlay-fundo-{v}.png").convert("RGBA") for v in (0, 40, 100)}
    f = fonte(22)
    for nome, clara, arq in (("escuro", False, extras[0]), ("claro", True, extras[1])):
        cena_inteira = fundo(arq, clara, LARG * 3, ALT)
        out = Image.new("RGB", (LARG * 3 + 20, ALT + 44), (16, 14, 18))
        d = ImageDraw.Draw(out)
        for i, v in enumerate((0, 40, 100)):
            quadro = cena_inteira.crop((i * LARG, 0, (i + 1) * LARG, ALT)).convert("RGBA")
            ov = ovs[v]
            k = min(1, (LARG - 60) / ov.width, (ALT - 40) / ov.height)
            ov = ov.resize((round(ov.width * k), round(ov.height * k)), Image.LANCZOS)
            quadro.alpha_composite(ov, ((LARG - ov.width) // 2, (ALT - ov.height) // 2))
            x = i * (LARG + 10)
            out.paste(quadro.convert("RGB"), (x, 44))
            d.text((x + 12, 10), f"Fundo {v}%", font=f, fill=(240, 212, 140))
        out.save(saida / f"overlay-fundo-{nome}.png", optimize=True)
        print(saida / f"overlay-fundo-{nome}.png")


if __name__ == "__main__":
    main()
