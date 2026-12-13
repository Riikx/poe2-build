# Versões

O que mudou em cada versão do PoE2 Build. A mais nova fica em cima.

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
