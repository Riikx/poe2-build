# Versões

O que mudou em cada versão do PoE2 Build. A mais nova fica em cima.

## 1.7.2 — 13/12/2026

Opção "Fundo transparente".

### Fundo transparente
- **⚙ → Overlay → Fundo transparente**, ligada por padrão. Ligada: o jogo aparece por trás do overlay e o WebView2
  monta a página com a placa de vídeo (como na 1.7.1). Desligada: volta ao modo da 1.7.0, com fundo sólido e sem a
  placa de vídeo montando a página (`--disable-gpu --disable-gpu-compositing`), e a memória volta ao nível da 1.7.0.
- As flags do WebView2 só mudam ao abrir o app. Por isso, ao trocar a opção, aparece "Reinicie o app para aplicar"
  com o botão **Reiniciar agora**, que salva tudo e abre o app de novo.
- Com a opção desligada, o controle "Fundo" (em ⚙ e na barra do overlay) fica desabilitado, com a explicação
  "ligue Fundo transparente para usar". O overlay e a seta de itens ficam com fundo sólido, sem contorno.
- A janela passou a ser criada pelo código (e não só pelo `tauri.conf.json`), para escolher as flags e a
  transparência na abertura.

### Consumo (release, overlay, 30 s parado e 30 s trocando de aba a cada 2 s; 2 rodadas alternadas)
| Modo | Memória parado | Memória trocando aba | CPU parado | CPU trocando aba | GPU do app parado | GPU do app trocando aba |
|---|---|---|---|---|---|---|
| Fundo transparente **ligado** | 77–78 MB | 85 MB | 0,03–0,05 s / 30 s | 0,34–0,42 s / 30 s | 0,00% | média 0,05%, pico 0,24–0,31% |
| Fundo transparente **desligado** (1.7.0) | 62 MB | 68 MB | 0,00–0,09 s / 30 s | 0,30–0,42 s / 30 s | 0,00% | média 0,01%, pico 0,06% |

- GPU medida pelos contadores do Windows (`GPU Engine\Utilization Percentage`), somando o app e os processos do
  WebView2, no motor mais ocupado de cada amostra, como o Gerenciador de Tarefas. **A GPU do app parado fica em 0%
  nos dois modos**, bem abaixo de 1–2%.
- O Gerenciador põe a GPU gasta para compor a tela no `dwm.exe` (o compositor do Windows), não no app. Medi o dwm
  também, com uma medição sem o app antes e depois de cada modo. Ele variou muito por causa de outras coisas na
  tela (7% a 22% sem o app):
  - com a medição sem o app em ~21%, os três (1.7.0, 1.7.2 desligado e 1.7.2 ligado) ficaram dentro de 1 ponto dela;
  - numa sessão anterior, com ~7% sem o app, o modo desligado (como a 1.7.0) deu 16–19% duas vezes seguidas, e o
    modo ligado ficou em 7,5%.
  Não consegui separar com certeza o efeito do app do resto da tela nesse caso.

### Testes
- `cargo test`: 73 (novo: flags do WebView2 por modo, sem acumular flags).
- `tests/transparente-e2e.mjs` (novo, 14 verificações): abre com a opção desligada (flags da 1.7.0, "Fundo"
  desabilitado, overlay sólido), liga, aparece "Reiniciar agora", reinicia de verdade e confere o fundo transparente
  e as flags da placa de vídeo. `atalhos-e2e` (43), `idioma-e2e` (77) e `etapas-e2e` (47) continuam passando.
  Todos com pastas de teste.

## 1.7.1 — 13/12/2026

Fundo transparente só no overlay e tela de atalhos.

### Fundo do overlay
- A "Opacidade" deixava a janela inteira transparente, com texto e ícones. Agora há dois controles em
  **⚙ → Overlay**:
  - **Fundo** (0% a 100%): só o fundo dos painéis fica transparente (`rgba` no fundo). Texto, ícones e setas
    continuam 100% visíveis.
  - **Texto e ícones** (60% a 100%, padrão 100%).
- Com o fundo abaixo de 60%, o texto (inclusive o dos botões e abas) ganha um contorno escuro fino e os ícones
  uma sombra curta, para continuar legíveis sobre o jogo. Com o fundo em 60% ou mais, nada disso aparece.
- **Fundo mais forte ao passar o mouse** (ligado por padrão): com o mouse em cima do overlay, o fundo vai a 90%.
- A **seta de itens** segue os mesmos controles. Ela agora é desenhada com alfa por pixel
  (`UpdateLayeredWindow`): o fundo some e o texto, o símbolo e a borda ficam.
- O controle da barra do overlay passou a ser o "Fundo". Tudo vale na hora, sem reiniciar, e fica salvo
  (`ov_fundo`, `ov_texto`, `ov_fundo_mouse`). A "opacidade" antiga vira o Fundo (0,88 → 88%).
- Para a janela deixar o jogo aparecer por trás, o WebView2 precisa compor a página pela placa de vídeo.
  Antes isso estava desligado (`--disable-gpu`). Agora a composição roda dentro do processo do navegador
  (`--in-process-gpu`, sem processo extra) e sem rasterizar pela GPU (`--disable-gpu-rasterization`). Foi a opção
  mais leve das testadas (ver Consumo).

### Atalhos
- **⚙ → Atalhos**: lista de todos os atalhos, com tecla, onde funciona (no jogo / no app / em qualquer lugar)
  e o que faz, em português ou inglês conforme o idioma.
- Cada um é editável com **apertar a tecla**. Os globais são registrados de novo na hora; enquanto você aperta
  a tecla nova, os antigos ficam pausados. O app recusa uma tecla que já seja de outro atalho do app ou que
  outro programa use, e volta ao atalho anterior. Avisa quando a tecla é comum no jogo (I, G, P, Tab, Espaço,
  Q–T, 1–5, Ctrl+C, Ctrl+Alt+C…) ou quando um atalho global não tem Ctrl/Alt. **Voltar ao padrão** em cada
  um. A busca (`Ctrl+F`) e o limpar (`Esc`) também são editáveis. As teclas dos painéis (I, G, P) usam a
  mesma gravação das abas automáticas. Só o `Ctrl+C` é fixo (é a tecla do jogo).
- Botão **?** no topo do app e na barra do overlay: resumo dos atalhos (Esc ou ✕ fecha).
- Os textos que citam um atalho (dicas dos botões, busca, itens) mostram a tecla atual.

### Lista final de atalhos (padrão)
| Tecla | Onde | O que faz |
|---|---|---|
| Ctrl+Shift+B | em qualquer lugar | mostra/esconde o app |
| **Ctrl+Shift+O** | em qualquer lugar | **alterna overlay / janela completa** |
| Ctrl+Shift+E | em qualquer lugar | marca o último item copiado como equipado |
| Ctrl+Shift+F | em qualquer lugar | fixa a seta de itens |
| Ctrl+Shift+X | em qualquer lugar | fecha a seta de itens |
| Ctrl+Shift+S | em qualquer lugar | lê a tela do jogo (um print sob comando) |
| Ctrl+F | no app | vai para a busca |
| Esc | no app | limpa a busca / fecha o resumo |
| I / G / P | no jogo | abrem Inventário / Gemas / Árvore: o overlay troca de aba |
| Ctrl+C | no jogo | copia o item: aparece a seta de comparação |

### Testes
- `cargo test`: 72 (novos: migração da opacidade, atalho repetido/inválido, alfa por pixel da seta).
- `tests/atalhos-e2e.mjs`: 43 verificações, incluindo fundo 0/40/100, contorno, mouse em cima, controles
  salvos, gravação, conflito, voltar ao padrão, busca no atalho novo, resumo no topo e no overlay, PT e EN.
  `idioma-e2e` (77) e `etapas-e2e` (47) continuam passando.
- Prints em `docs/prints/`: `overlay-fundo-escuro.png` e `overlay-fundo-claro.png` (Fundo 0%, 40% e 100%),
  `ajustes-atalhos.png` e `atalhos-resumo.png`. Os prints do jogo que havia neste PC estão só na nuvem do
  OneDrive (o OneDrive não estava aberto). Por isso as cenas escura e clara são geradas por
  `scripts/prints-fundo.py`, sem arte do jogo; o script aceita prints do jogo para refazê-las.

### Consumo
Release, 30 s parado, medido 2 vezes cada, alternando as versões, com pastas de teste:

| Tela | 1.7.0 | 1.7.1 |
|---|---|---|
| Overlay | 63–65 MB (7 processos) | 73–75 MB (6 processos) |
| Janela completa, Agora | 75–77 MB | 91–95 MB |
| CPU parado | 0–0,03 s em 30 s | 0–0,11 s em 30 s |

A memória subiu: cerca de **+10 MB no overlay** e **+15 a 18 MB na janela completa**. É o custo de o WebView2 compor
a página pela placa de vídeo, que é o que deixa a janela realmente transparente por pixel; com a composição
desligada (como antes), o fundo não fica transparente. Opções testadas no overlay (exe de teste):

| Opção | Overlay | Transparente? |
|---|---|---|
| GPU desligada (1.7.0) | 64–67 MB | não |
| Só `--disable-gpu` | — | não |
| Composição na GPU, processo separado | 80–83 MB | sim |
| `--disable-gpu-rasterization` | 81–83 MB | sim |
| **`--in-process-gpu --disable-gpu-rasterization` (escolhida)** | 75–76 MB | sim |
| a escolhida + `--enable-low-end-device-mode` | 77–78 MB | sim |

A CPU parada continua praticamente zero.

## 1.7.0 — 13/12/2026

Etapas completas do guia (lidas da página da Mobalytics) e leitor de arquivos `.build`.

### Etapas do guia
- A build Shadow · Adagas agora tem as 4 etapas do guia (Atos 1-2, 2-3, 3-4 e 4-5+), tiradas de
  `build-completa-mobalytics.json`. Ele substitui as etapas antigas da aba Gemas, que tinham lacunas.
- A etapa atual vem do ato do Client.txt: é a última cujo primeiro ato já chegou (Ato 4 → "Atos 4-5+").
- **Gemas**: cartões como na Mobalytics, com suportes, set de armas e atributos para os suportes, mais
  "O que mudou" em relação à etapa anterior. Isso inclui gemas que entram e saem (Herald of Ash, com Magnified
  Area II e Elemental Focus, só nos Atos 3-4), suportes novos e trocas I → II. O que é novo fica marcado.
- **Aviso de etapa** no overlay e na tela Agora quando a etapa muda ("Nova etapa do guia: …").
- **Equipamento**: boneco com o item sugerido de cada espaço (nome e base), o número da prioridade do guia e os
  afixos desejados ao passar o mouse. Os afixos estão em português quando a tradução foi conferida nas páginas
  de itens do poe2db. Embaixo: set 2 de armas, frascos e patuás.
- **Seta de itens por etapa**: os afixos sugeridos de cada espaço passam a contar naquele espaço (peso "alto").
  Nos Atos 4-5+, Espírito e +2 de nível de projétil contam no amuleto; velocidade de ataque e roubo de mana
  contam nas luvas. A tela de Equipamento lista o que a etapa acrescentou. O leitor de itens passou a entender
  Espírito, +nível de projétil e de magia, velocidade de ataque e de conjuração, escudo de energia, mana,
  roubo de vida e de mana, crítico, dano mágico, de frio e elétrico (PT e EN).
- **Árvore**: notáveis na ordem do planner, com os novos de cada etapa marcados (11 → 15 → 23 → 27).
  **Ascendência**: ordem do arquivo (Maligaro's Workshop → The Grand Heist → Cadigan's Forge).
- **Dados que faltam**: o arquivo novo preenche o segundo suporte do Shroud, as gemas dos Atos 2-3 e 3-4 e os
  notáveis em ordem; esses itens saíram da lista e o "não informado no guia" sumiu dessas telas. Entraram
  na lista as gemas sem suportes no guia (Blade of Night, Contagion, Eclipse e Pounce) e o afixo sem tradução
  conferida ("Leeches 0.5% of Physical Damage as Life").
- 61 nomes novos com português do poe2db (gemas, suportes, notáveis e itens base) e os ícones deles.

### Importar .build
- **⚙ → Builds → Importar .build** (pode escolher vários arquivos). Lê autor, nome, link, ascendência, gemas e
  suportes, passivas e itens (`additional_text`: nome na 1ª linha, afixos numerados, o resto como notas).
- Os ids internos do jogo (ex.: `Metadata/Items/Gems/SupportGemMartialTempoTwo` = Rapid Attacks II,
  `shadow_class_start7` = Nimble Hands) viram nomes por uma tabela guardada no app (`assets/ids-poe2db.json`,
  789 gemas e 1337 passivas, em inglês e português), montada a partir do poe2db por
  `scripts/tabela-ids-poe2db.py`. Funciona sem internet.
- Ids sem nome aparecem como o id e vão para "Dados que faltam", junto com as passivas pequenas
  (ex.: `attack_speed25`, que não têm nome próprio).
- `level_interval` de gemas e itens vira aviso por nível no overlay: "Nível 22: entra Whirling Blades",
  "Nível 35: entra Gold Amulet". Esse aviso tem prioridade sobre o aviso de etapa.
- Os afixos dos itens entram nos pesos da seta, como nas etapas do guia.
- Quando a etapa já existe numa build do app (mesmo `arquivo_build`, como as etapas Screamheart do guia), os dois
  são juntados: o JSON mantém o set, a prioridade e a ordem dos notáveis, e o `.build` acrescenta os níveis de
  entrada e as notas. Sem build parecida, vira uma build nova só com o que o `.build` tem. Ela não tem o roteiro
  dos atos, e a aba Atos some.

### Testes
- Rust (69): etapa pelo ato e pelo nível; pesos dos Atos 4-5+ (Espírito e projétil no amuleto); afixos em PT;
  leitor de `.build` com a tabela offline; junção com o guia; nome da build importada.
- `tests/etapas-e2e.mjs` (47 verificações, Client.txt falso na pasta de teste):
  - etapa pelo ato;
  - Herald of Ash nos Atos 3-4;
  - aviso no overlay;
  - pesos e seta do amuleto;
  - boneco e afixos;
  - 27 notáveis;
  - junção com o guia e "Nível 35: entra Gold Amulet";
  - os 4 arquivos do Cold Spark (nível 22: entra Elemental Weakness) e o do Screamheart.
- `tests/idioma-e2e.mjs`: 77 verificações, sem falhas.
- Prints em `docs/prints/` (gemas-etapas, equip-sugerido, arvore-etapas, overlay-etapa, aviso-nivel,
  coldspark-gemas, importar-build).

### Consumo
Release, mesmos dados de teste, medido alternando com a 1.6.1 (memória privada de todos os processos, como no
Gerenciador; 30 s parado):

| | 1.6.1 | 1.7.0 |
|---|---|---|
| Janela completa (Agora) | 74–77 MB | 74–78 MB |
| Aba Gemas | 69–70 MB | 70–74 MB |
| Overlay | 54–64 MB | 65–67 MB |
| CPU parado | 0–0,09 s em 30 s | 0–0,14 s em 30 s |

O overlay ficou cerca de 3 MB acima (renderer +2,6 MB, app +0,4 MB): as etapas, os afixos em PT/EN e o código
novo das telas. Para reduzir, a lista de ids de passivas não vai mais para a tela, só a contagem. A tabela do
poe2db (200 KB) só é lida ao importar um `.build`.

## 1.6.1 — 13/12/2026

Correção dos 3 limites do idioma da 1.6.0.

### Texto do guia em inglês
- Os 330 textos da build (objetivos, rotas, recompensas, dicas, rotação, "para que serve", notas, novidades e
  "faltando") agora são `{ "pt": "...", "en": "..." }`, todos traduzidos para o inglês com os mesmos `{{Nome}}`.
- O modo English usa o "en"; Português, Misto e Misto com tradução usam o "pt".
- Texto sem "en" aparece em português e é contado em "Dados que faltam" (hoje: nenhum).
- O Rust continua interpretando o texto pelo português (recompensas somadas, falas de NPC). O OCR procura as missões
  nos dois idiomas, porque o jogo pode estar em PT ou EN.

### Concordância
- Nenhum nome do jogo fica mais logo depois de artigo ou de preposição com artigo ("a chave do Provação do Caos").
  64 textos em português foram reescritos: o nome vem depois de dois-pontos, de travessão, de um substantivo
  ("o chefe {{King in the Mists}}", "o NPC {{Hooded One}}") ou sem artigo. Lista completa em
  `docs/concordancia-1.6.1.md`.

### Plurais
- `{{Nome|plural}}` usa `pt_plural`/`en_plural` de `"nomes"`. Sem plural, mostra o singular.
- O poe2db não tem plural oficial dos Soul Cores, então o texto usa o singular com a quantidade:
  "{{Medium Soul Core}} x2" (antes "2 Medium Soul Cores") e "Usar {{Small Soul Core}} nas portas" (antes
  "Small Soul Cores", em inglês em todos os modos). "Medium Soul Core" entrou em `"nomes"` (Núcleo d'Alma Mediano).

### Tabela de gemas
- No modo Misto com tradução, o nome em inglês vai numa segunda linha, menor e mais clara, em vez de entre
  parênteses (Agora, Gemas e overlay). A tabela não fica mais apertada.

### Correções
- A tela Agora usava o texto de recompensa vindo do Rust como texto simples; agora escolhe o idioma antes.
- "· boss:" é reconhecido como "· chefe:" no objetivo; os ícones de recompensa reconhecem PT e EN.

### Testes
- Rust (59): todo texto com PT e EN e os mesmos nomes marcados; nenhum artigo antes de nome em PT; plurais só com
  nome oficial e nenhum plural "solto" de nome do jogo.
- `tests/idioma-e2e.mjs` (77 verificações): texto do guia no idioma, concordância na tela ("mate o chefe Rei nas
  Brumas"), plural com e sem nome oficial, segunda linha nas gemas, busca por "mantimentos" e "supplies" em todos
  os modos, além do que já testava.
- Prints dos 4 modos em `docs/prints/`.

### Consumo (release, 30 s parado, alternando as versões)
| | 1.6.0 | 1.6.1 |
|---|---|---|
| Janela completa, Agora | 74–77 MB | 73–79 MB |
| Overlay | 62–65 MB | 65 MB |
| Renderer (página) | 24 MB | 23–29 MB |
| CPU parado | ~0 | ~0 |

A build ficou maior (cada texto tem PT e EN). Na página isso aparece às vezes como +3 a 5 MB, que somem na medição
seguinte (coleta de lixo); a menor medição da 1.6.1 foi abaixo da 1.6.0.

## 1.6.0 — 13/12/2026

### Idioma (⚙ → Idioma)
- 4 modos, com troca na hora, sem reiniciar (vale também para o overlay e para a seta de itens):
  - **Português**: interface e nomes do jogo em PT, como no cliente PT-BR ("Arredores de Vastiri", "Golpe da Víbora").
  - **English**: interface e nomes do jogo em EN ("Vastiri Outskirts", "Viper Strike").
  - **Misto** (padrão): interface em PT e nomes do jogo em EN ("Matar Rudja na Mawdun Mine").
  - **Misto com tradução**: interface em PT e nome do jogo em PT com o EN entre parênteses
    ("Mina Mawdun (Mawdun Mine)").
- Todos os textos da interface ficam em `ui/i18n/pt-BR.json` e `ui/i18n/en.json`, inclusive os que vêm do Rust
  (seta de itens, nomes dos espaços, mensagens do Client.txt, dos códigos de área, do OCR e da calibração).
- Nomes do jogo (áreas, gemas, suportes, itens, chefes, nós de ascendência) agora ficam em `"nomes"` na build,
  com PT e EN oficiais do poe2db (239 nomes). No texto, `{{Nome}}` mostra o nome no idioma escolhido.
- O que o poe2db não tem em português aparece em inglês e está listado em "faltando" (44 nomes, como Azarian,
  Queen of Filth, Yama the White, Silent Hall, Orok Campsite).
- O texto do guia continua em português; mudam a interface e os nomes do jogo.
- A **busca (Ctrl+F)** acha pelos dois idiomas em qualquer modo ("Golpe da Víbora" ou "Viper Strike").
- O idioma do app é separado do idioma do jogo: Client.txt, Ctrl+C dos itens e OCR continuam entendendo PT e EN.
- No inglês, números com ponto decimal (11.7); no português, com vírgula (11,7).

### Correções
- A CSP do app bloqueava a leitura de arquivos locais da interface (`connect-src` sem `'self'`); o teste novo
  pegou isso.

### Testes
- Rust (56): as mesmas chaves nos dois arquivos de idioma, toda chave usada no Rust existe, troca de idioma,
  seta em PT e EN nos 4 modos, e todo `{{Nome}}` da build com PT e EN em `"nomes"`.
- `tests/idioma-e2e.mjs`: abre o app de verdade (dados e perfil do WebView2 de teste) e confere os 4 modos, a
  troca sem reiniciar (também com o overlay aberto), a busca nos dois idiomas e a seta (45 verificações).

### Consumo (release, medido 2 vezes cada, alternando as versões, 30 s parado)
| | 1.5.0 | 1.6.0 |
|---|---|---|
| Janela completa, Agora | 73–75 MB | 74–78 MB |
| Overlay | 61–64 MB | 62–67 MB |
| Processo do app | 4,4 MB | 5,4 MB |
| Renderer (página) | 24 MB / 17 MB | 24 MB / 17 MB |
| CPU parado | ~0 | ~0 |

O processo do app cresceu cerca de 1 MB (tabelas de idioma e a build com os nomes PT/EN). O resto é variação
normal do WebView2 entre medições.

## 1.5.0 — 13/12/2026

### Interface nova
- Menu na **lateral** em vez de abas: Agora, Atos 1–6 (com progresso), Gemas, Ascendência, Árvore, Equipamento e
  Rotação. O item aberto fica com brilho dourado. Embaixo: versão do app e se o Client.txt está sendo lido.
- **Barra de cima**: nome do app, seletor de build, local atual ("📍 área · nível · Ato N"), botão Overlay e ⚙.
- Tema escuro com molduras douradas finas e cantos ornamentados. Títulos em **Cinzel** e textos em **Inter**,
  as duas fontes embutidas no app (licença OFL em `ui/fonts/`), sem internet. Sem animações e sem blur.
- Cores: verde = feito/bom, dourado = atual/destaque, vermelho = faltando/ruim, âmbar = atenção.
- Todo texto vem da build ou da detecção. O que o guia não tem aparece como "não informado no guia".

### Agora
- Faixa **Próximo objetivo** com o objetivo da rota e o chefe.
- **Missões do Ato**: ✓ feitas (as automáticas têm "desfazer"), ➜ agora, ○ próximas e ★ recompensas opcionais
  ainda não pegas, com o prêmio.
- **Faça agora**: próxima gema (Uncut Skill Gem, pelo plano de gemas), próximo ponto de ascendência (onde ganhar
  → qual nó) e o espaço de equipamento mais fraco.
- **Recompensas permanentes**, somadas pelas checklists: Espírito x/100, pontos de passiva de set x/24, pontos de
  ascendência da campanha x/4, Vida máxima (+20 e 5%) e resistências de missão (frio, raio, fogo: 10% cada).
- **Linha da campanha** (Ato 1–6 com %), **Gemas atuais** (suportes e para que serve), **Equipamento (resumo)**
  com o boneco e as próximas melhorias.
- **Alertas** só do que o app sabe: resistência abaixo de 75% (itens marcados + missões), nível abaixo do sugerido
  para o chefe, Client.txt parado, nível suspeito e recompensa permanente esquecida na área que você acabou de
  sair (com "peguei" e "ok").

### Atos 1–6
- Progresso dos 6 atos no topo. Cada ato mostra a rota e as listas, as **recompensas** com ícone por tipo
  (Espírito, passiva, Vida, resistência, charm) e o **resumo da campanha** com o nível sugerido para o chefe
  final (quando o guia informa).

### Gemas
- Etapas: Ato 1, Ato 2, Ato 3, Atos 3–4, Ato 5, Nível 52 e Endgame, com a etapa atual destacada.
- Tabela com gema, suportes, set de armas e quando pegar (✓ quando a etapa já passou ou a gema foi pega).
- Ao lado: barra de **Espírito** e as gemas de espírito que cabem. Embaixo: "Próxima mudança".
- O guia só detalha por escrito os Atos 1–2. As outras etapas dizem isso, em vez de inventar.

### Ascendência, Árvore, Equipamento, Rotação
- **Ascendência**: ordem com ícones, alerta do Cadigan's Forge e um cartão de **pontos** ganhos pelas checklists.
  Novos itens nas recompensas: Trial of the Sekhemas (Ato 2) e Trial of Chaos (Ato 3), +2 pontos cada.
- **Árvore**: sem árvore falsa. Mostra "não informado no guia", as dicas e um espaço para importar do Path of
  Building no futuro.
- **Equipamento**: boneco no layout do inventário (Set I, mão secundária, Set II com adaga + talismã para o Pounce),
  2 frascos e até 6 charms. Cada espaço mostra a nota e a cor. Passe o mouse para ver o que procurar e o que você
  usa. Ao lado: resistências, próximas melhorias e o último item copiado.
- **Rotação**: os três combos em sequência, o ciclo de dano explicado e o aviso do Impale.

### Overlay
- Mais simples: local, próximo objetivo, gemas atuais e um alerta, com a mesma moldura.

### Outras mudanças
- As resistências das recompensas de missão marcadas agora entram nas comparações de itens e no Equipamento.
- Ícones novos (poe2db): capacete, peitoral e cinto.

### Consumo (medido com perfil WebView2 isolado, 30 s parado)
| | 1.4.0 | 1.5.0 |
|---|---|---|
| Overlay | 59–62 MB | 61–64 MB (dentro da variação) |
| Janela completa, tela Agora | 64–65 MB | 74 MB |
| CPU parado | ~0 | ~0 |

A tela Agora mostra bem mais coisa ao mesmo tempo. As molduras foram refeitas para pesar menos (de 83 para 74 MB),
mas o conteúdo extra custa cerca de 9 MB. As outras telas e o overlay ficam iguais à 1.4.0.

## 1.4.0 — 13/12/2026

### Novo: abas automáticas no overlay
- O overlay ganhou as abas **Agora · Inventário · Gemas · Árvore**.
- Quando você abre o Inventário, as Gemas/Habilidades ou a Árvore passiva no jogo, o overlay vai para a aba
  correspondente. Quando o painel fecha, ele volta para a aba anterior.
- Teclas padrão do PoE 2: **I**, **G** e **P**. Em ⚙ → Abas automáticas dá para gravar a sua tecla com o botão
  "apertar a tecla".
- O app só escuta essas teclas, e só com o PoE 2 em foco. Ele não bloqueia nem reenvia nada, e ignora tecla
  segurada e combinações com Ctrl/Alt.
- **Calibração** (opcional, em ⚙):
  - com o painel fechado, clique em calibrar e aperte a tecla do painel duas vezes no jogo (abre e fecha);
  - o app guarda as duas imagens da faixa do título e descobre sozinho de que lado o painel fica;
  - depois disso, a cada tecla dos painéis, Esc, espaço ou clique fora do painel, o app tira **um** print
    pequeno só dessa faixa e confere se o painel abriu ou fechou. Nunca em loop.
- **Sem calibração**, a tecla alterna a aba e Esc volta para Agora.
- O gancho de mouse só existe enquanto um painel calibrado está aberto.
- Pode ser desligado no ⚙. No Modo jogo há a opção "Pausar também as abas automáticas".

### Aba Inventário
- Uma linha por espaço (arma, mão secundária, capacete, peitoral, luvas, botas, anéis, amuleto, cinto, charms e
  frascos), com ícone, item equipado (Ctrl+Shift+E), nota atual e "procure: …" com os 2–3 atributos mais
  importantes para aquele espaço segundo os pesos da build.
- O espaço mais fraco fica em vermelho, e as resistências abaixo de 75% também.
- Espaço sem item: "marque com Ctrl+C e depois Ctrl+Shift+E".

### Aba Gemas
- Gema principal → suportes, na ordem de montar, com ícone, nome e set de armas.
- As gemas ficam separadas em "Já pode usar no seu nível", "Próxima a liberar (nível X)" e "Mais tarde".
- **Próxima Uncut Gem**: diz em qual gema usar a próxima Uncut Skill, Support e Spirit Gem, seguindo a ordem do
  leveling (`gemas.ordem_leveling` na build). O botão "✓ peguei" passa para a próxima.
- Tem a mesma seta ▸ de detalhes.

### Aba Árvore
- Mostra os nós e notáveis da build em ordem. O guia ainda não lista notáveis, então aparece "não informado no
  guia", junto com as dicas gerais.

### Outros
- Na build, "nível de hab. corpo a corpo" passou a valer só em luvas, arma e amuleto (como diz o guia), o que
  também deixa a seta do Ctrl+C mais certa.
- Testes novos:
  - uma janela falsa no lugar do jogo, que desenha ou não o título do painel, com teclas simuladas passando
    pelo mesmo filtro do gancho;
  - a calibração;
  - o "procure", o espaço mais fraco e o plano de gemas;
  - a instalação dos ganchos.

## 1.3.0 — 12/12/2026

### Corrigido: nível e área errados no jogo de verdade
- **Nível de outro personagem**: o nível e as mortes agora vêm só do personagem acompanhado. Antes, valia
  o último "chegou ao nível" do log, de qualquer personagem.
- **⚙ → Personagem acompanhado**: lista os personagens achados no log (nome, classe, último nível). O modo
  **Automático** segue o último personagem da classe da build (`classes_log`) que subiu de nível, e dá para
  fixar outro. Substitui o antigo campo de texto "Personagem".
- **Aviso de nível suspeito**: se o nível do personagem estiver mais de 15 acima ou abaixo do nível da área,
  aparece "⚠ nível parece errado, confira o personagem em ⚙" na aba Agora, no topo e no overlay.
- **Área travada**:
  - o Client.txt é aberto com compartilhamento total, para funcionar enquanto o jogo usa o arquivo;
  - o arquivo é reaberto quando é zerado ou trocado por outro;
  - a data de modificação mostra se ele está sendo atualizado.
- **Arquivo errado**:
  - o ⚙ mostra o caminho, a última modificação e a última linha lida;
  - se o PoE 2 estiver aberto e o arquivo não mudar por mais de 2 min, aparece "este Client.txt não está
    sendo atualizado", com sugestões de outros Client.txt (Steam e versão independente) e botão **Usar**.
- Testes com um log falso de dois personagens (um antigo de nível 57 e um Shadow recente de nível 14), e com o
  arquivo sendo escrito, zerado e trocado enquanto o app lê.

### Novo: missões marcadas pelas falas de NPC
- As falas de NPC gravadas no Client.txt (ex.: `Leitis: …`) marcam o objetivo que cita aquele NPC quando você
  está na área dele ou na cidade do ato. A leitura do log é a mesma de antes; nada foi lido a mais.
- O objetivo marcado assim mostra **✓ automático** com o botão **desfazer**. Depois de desfeito, ele não é
  marcado de novo sozinho.
- O chat de jogadores é ignorado.
- Na build:
  - `npcs` traz os nomes em PT/EN e, se precisar, `atos`;
  - `cidade` foi adicionada em cada ato;
  - `"auto": false` desliga a marcação automática de um objetivo.
- Testes com linhas reais do log.

### Novo: detalhes das Gemas atuais
- Cada gema da lista "Gemas atuais" ganhou uma seta ▸/▾ que mostra, logo abaixo:
  - a gema principal e cada suporte, com ícone, nome, Set 1/Set 2 e uma linha de descrição em português;
  - um suporte que falta aparece como "— vazio" ou "não informado no guia";
  - a linha "Para que serve na build".
- No overlay, só uma gema fica aberta por vez; na janela completa, várias podem ficar abertas. O app lembra
  quais estavam abertas, e o clique não tira o foco do jogo.
- As descrições ficam no JSON da build: `descricao` e `funcao` em cada habilidade, e `suportes_info`.

## 1.2.0

### Novo: aprende os códigos de área sozinho
- Quando o log mostra um código de área (`G1_14`, `G4_1`…) que a build não tem, o app procura o nome da área na
  rota. Se achar, guarda o par em `aprendidos.json` e passa a usar esse código.
- Novo **⚙ → Códigos de área**:
  - confirma os códigos marcados como suposição (`codigos_supostos`) e os prefixos `G1_`…`G6_` de cada ato;
  - lista as áreas desconhecidas, com as opções **Associar** e **Ignorar**;
  - **Exportar códigos aprendidos** gera o trecho para colar no JSON da build.

## 1.1.1

- Rotas dos Atos 2 a 6 adicionadas à build Shadow · Infiltrator — Adagas, com áreas, códigos, chefes e metas
  de nível.

## 1.1.0

- **Itens com Ctrl+C**: uma seta ↑/↓/=/✕ perto do cursor compara o item copiado com o equipado, usando os pesos
  da build (`pesosItens`) e mostrando até 3 linhas do que muda. **Ctrl+Shift+E** marca o item como equipado.
- **Leitura de tela sob comando** (**Ctrl+Shift+S**): tira um print só da janela do jogo, passa pelo OCR do
  Windows e marca as missões concluídas. Tem **Desfazer**.
- **Modo jogo**: pausa o servidor do celular e a leitura de tela.
- **Sessão**: tempo por ato e por área, mortes e avisos ao subir de nível (gemas liberadas e metas de nível).
- **API oficial da GGG** opcional: o token fica criptografado no PC, nunca a senha.

## 1.0.0

- Primeira versão: app leve para Windows (Tauri + WebView2), offline, para consultar a build enquanto joga.
- Lê só o fim do Client.txt para saber a área atual, o nível e as mortes.
- Inclui:
  - checklist por ato que segue a área;
  - overlay que não tira o foco do jogo;
  - abas de gemas, ascendência, árvore, equipamento e rotação;
  - busca e ícones;
  - atalhos globais.
- Regras: não lê a memória do jogo, não injeta nada, não captura a rede e não envia teclas ou cliques ao jogo.
