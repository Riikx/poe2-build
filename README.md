# PoE2 Build — consulta leve de builds de Path of Exile 2

App de desktop para Windows (Tauri + WebView2) para consultar a build enquanto você joga.
Funciona 100% offline, sem animações e sem buscar nada na internet enquanto roda.

O que mudou em cada versão: [CHANGELOG.md](CHANGELOG.md). Instaladores: aba **Releases** do GitHub.

## Instalar

1. Rode `instalador\PoE2 Build_1.7.2_x64-setup.exe` (instala só para o seu usuário, sem pedir administrador).
   Se preferir, use o `instalador\PoE2 Build_1.7.2_x64_pt-BR.msi`.
2. Abra o **PoE2 Build** pelo menu Iniciar.
3. Clique em **⚙** e escolha o `Client.txt` do jogo. O app sugere o caminho se encontrar
   (ex.: `D:\SteamLibrary\steamapps\common\Path of Exile 2\logs\Client.txt`).
4. No jogo, use o modo de vídeo **Tela cheia em janela** (*Windowed Fullscreen*) para o overlay aparecer por cima.

### Atalhos

| Atalho (padrão) | Onde funciona | Ação |
|---|---|---|
| `Ctrl+Shift+B` | em qualquer lugar | mostra/esconde o app (o overlay aparece sem tirar o foco do jogo) |
| `Ctrl+Shift+O` | em qualquer lugar | alterna entre overlay e janela completa |
| `Ctrl+Shift+E` | em qualquer lugar | marca o último item copiado (Ctrl+C) como **equipado** |
| `Ctrl+Shift+F` | em qualquer lugar | fixa a seta do item na tela (não some sozinha) |
| `Ctrl+Shift+X` | em qualquer lugar | fecha a seta |
| `Ctrl+Shift+S` | em qualquer lugar | lê as missões da tela **uma vez** (print só da janela do jogo + OCR do Windows) |
| `Ctrl+F` | no app | vai para a busca |
| `Esc` | no app | limpa a busca / fecha o resumo de atalhos |
| `I`, `G`, `P` | no jogo | teclas do jogo que abrem Inventário, Gemas e Árvore: o overlay troca de aba |
| `Ctrl+C` | no jogo | copia o item sob o mouse: aparece a seta de comparação (tecla do próprio jogo) |

**⚙ → Atalhos** lista todos, em português ou inglês conforme o idioma. Para trocar: **apertar a tecla** e
apertar a combinação nova. Vale na hora, sem reiniciar. O app recusa uma tecla que já seja de outro atalho do app
ou que outro programa já use, e avisa quando ela é uma tecla comum do jogo (I, G, P, Tab, Espaço, Q–T, 1–5,
Ctrl+C…) ou não tem Ctrl/Alt. **Voltar ao padrão** desfaz. Só o `Ctrl+C` é fixo (é a tecla do jogo).
O botão **?** no topo do app e na barra do overlay abre um resumo dos atalhos.

### Fundo do overlay

Em **⚙ → Overlay**:
- **Fundo transparente** (ligado por padrão): o jogo aparece por trás do overlay. Para isso o WebView2 monta a
  página com a placa de vídeo, o que usa cerca de 10 MB a mais no overlay. Desligado, o app volta ao modo da
  1.7.0: fundo sólido e a página montada sem a placa de vídeo. A troca vale ao reiniciar (o app mostra
  **Reiniciar agora**). Com ela desligada, o controle "Fundo" fica desabilitado.
- **Fundo** (0% a 100%): só o fundo dos painéis fica transparente. Texto, ícones e setas continuam visíveis.
- **Texto e ícones** (60% a 100%, padrão 100%).
- Com o fundo abaixo de 60%, texto e ícones ganham um contorno escuro fino para continuar legíveis sobre o jogo.
- **Fundo mais forte ao passar o mouse**: com o mouse em cima do overlay, o fundo vai a 90%.
- A seta de itens segue os mesmos controles. O controle da barra do overlay também é o "Fundo".
  Tudo vale na hora e fica salvo.

| Fundo | Cena escura | Cena clara |
|---|---|---|
| 0%, 40% e 100% | ![](docs/prints/overlay-fundo-escuro.png) | ![](docs/prints/overlay-fundo-claro.png) |

Os prints são cenas de teste geradas por `scripts/prints-fundo.py`, sem arte do jogo. O script aceita dois prints
do jogo, um escuro e um claro, para refazer as imagens sobre o jogo de verdade.

## Telas

- **Agora**: próximo objetivo, missões do ato, "faça agora" (gema, ascendência, equipamento), recompensas
  permanentes somadas pelas checklists (Espírito, pontos de set, ascendência, Vida, resistências de missão),
  linha da campanha, gemas atuais, resumo do equipamento e alertas.
- **Atos 1–6**: progresso, rota, recompensas do ato e nível sugerido do chefe final.
- **Gemas** (por etapa), **Ascendência**, **Árvore**, **Equipamento** (boneco no layout do inventário) e
  **Rotação**.
- Tudo vem da build ou da detecção. O que falta no guia aparece como "não informado no guia".

## Etapas do guia

A build Shadow · Adagas tem as 4 etapas do guia da Mobalytics: Atos 1-2, 2-3, 3-4 e 4-5+. A etapa atual vem do
ato do Client.txt: é a última cujo primeiro ato já chegou (no Ato 4 vale "Atos 4-5+"). Sem Client.txt, vale o
ato marcado em **Atos**.

- **Gemas**: um cartão por gema, com os suportes, o set de armas e os atributos que os suportes pedem. Embaixo,
  "O que mudou" em relação à etapa anterior: gemas que entram ou saem (Herald of Ash entra nos Atos 3-4),
  suportes novos e trocas de nível (Brutality I → Brutality II). O que é novo fica marcado.
- **Aviso de etapa**: ao trocar de etapa, o overlay e a tela Agora mostram "Nova etapa do guia". Um aviso por
  nível ("Nível 35: entra Gold Amulet") tem prioridade e aparece antes.
- **Equipamento**: boneco com o item sugerido de cada espaço (nome e tipo de base) e o número da prioridade do
  guia. Passe o mouse para ver os afixos desejados, em português quando a tradução foi conferida no poe2db.
  Embaixo ficam o set 2 de armas, os frascos e os patuás.
- **Seta de itens por etapa**: os afixos de cada espaço passam a contar naquele espaço, com peso "alto". Exemplo:
  nos Atos 4-5+, Espírito e +nível de projétil contam no amuleto. A tela de Equipamento lista o que a etapa
  acrescentou. Os pesos que você edita não guardam esses acréscimos.
- **Árvore**: notáveis na ordem do planner, com os novos da etapa marcados. **Ascendência**: a ordem do
  arquivo do guia.

## Importar .build da Mobalytics

**⚙ → Builds → Importar .build** lê os arquivos que o planner da Mobalytics exporta. Dá para escolher vários de
uma vez, por exemplo as 4 etapas de um guia. Funciona sem internet: os nomes vêm de `assets/ids-poe2db.json`,
uma tabela de 789 gemas e 1337 passivas (id interno do jogo → nome em inglês e português). A tabela foi montada
a partir do poe2db por `scripts/tabela-ids-poe2db.py`.

Do arquivo o app lê:
- autor, nome e link;
- ascendência: só "Shadow2" tem nome conferido (Infiltrator), as outras aparecem com o id;
- gemas e suportes, com o nível de entrada (`level_interval`);
- passivas: notáveis e keystones pelo nome, ascendência à parte, passivas pequenas só contadas;
- itens: o nome na 1ª linha, os afixos numerados e o resto como notas.

O nível de entrada vira aviso no overlay: "Nível 22: entra Whirling Blades". As etapas seguem o ato do nome
("Acts 1-2"). Quando todas as etapas têm faixa de nível ("Act 1 (1-15)"), seguem o nível.

- O `.build` não traz o set de armas de cada gema, a prioridade de equipamento nem a ordem dos notáveis.
- **Mesma build do app**: se a etapa existe numa build do app com o mesmo nome de arquivo (`"arquivo_build"`),
  os dois são juntados. O JSON mantém o set, a prioridade e a ordem; o `.build` acrescenta os níveis de entrada
  e as notas. A build juntada é salva em `%APPDATA%\com.poe2build.app\builds\` e passa a valer no lugar da do
  app. Apague esse arquivo para voltar à do app.
- **Build nova**: sem build parecida, vira uma build nova, só com o que o `.build` tem. Ela não tem o roteiro
  dos atos, e o resto não é inventado.
- **Faltando**: ids sem nome aparecem como o id e são listados em "Dados que faltam", assim como as passivas
  pequenas e os afixos sem tradução.
- Fontes Cinzel e Inter embutidas (`ui/fonts/`, licença OFL). Para uma arte de fundo no topo da tela Agora,
  ponha `ui/img/banner.webp` (menos de 150 KB) e troque `TEM_BANNER` para `true` em `ui/app.js`.

## Idioma

Em **⚙ → Idioma**, com 4 modos (a troca vale na hora, inclusive no overlay e na seta de itens):

| Modo | Interface | Nomes do jogo | Exemplo |
|---|---|---|---|
| Português | PT | PT (como no cliente PT-BR) | Matar Rudja na Mina Mawdun |
| English | EN | EN | Vastiri Outskirts, Viper Strike |
| **Misto** (padrão) | PT | EN | Matar Rudja na Mawdun Mine |
| Misto com tradução | PT | PT (EN) | Mina Mawdun (Mawdun Mine) |

- Os textos da interface ficam em `ui/i18n/pt-BR.json` e `ui/i18n/en.json` (as mesmas chaves nos dois).
- Os nomes do jogo vêm de `"nomes"` na build, com os nomes oficiais do poe2db. O que não tem nome em português
  aparece em inglês e está listado em "faltando".
- Os textos da build (objetivos, dicas, rotação, "para que serve"…) têm português e inglês: `{ "pt": "...", "en": "..." }`.
  O modo English usa o "en"; os outros, o "pt". Texto sem "en" aparece em português e é contado em "Dados que faltam".
- Concordância: em português, o nome do jogo nunca vem logo depois de artigo ("o", "da", "no"…), porque o gênero muda
  com o idioma. Use dois-pontos, travessão, um substantivo ("o chefe {{King in the Mists}}") ou nenhum artigo.
  Veja `docs/concordancia-1.6.1.md`.
- Plural: `{{Nome|plural}}` usa `pt_plural`/`en_plural` de `"nomes"`. Sem plural oficial no poe2db, escreva o singular
  com a quantidade (`{{Medium Soul Core}} x2`).
- No modo "misto com tradução", as tabelas de gemas mostram o nome em inglês numa segunda linha, menor.
- Prints de cada modo: `docs/prints/`.
- A busca (Ctrl+F) acha pelos dois idiomas em qualquer modo.
- O idioma do app não muda a leitura do jogo: Client.txt, Ctrl+C dos itens e OCR entendem PT e EN sempre.

## O que o app acompanha pelo Client.txt

- **Área atual** (o jogo em português grava `[SCENE] Set Source [Nome da área]`; o app entende nomes em PT e EN
  e também os códigos `G1_4`, `G2_1`…).
- **Nível**: "chegou ao nível X" / "is now level X". Quando sobe, avisa no overlay se alguma gema ou suporte
  da build ficou disponível nesse nível (tabela `gemas.niveis` da build).
- **Mortes**: contador da sessão e área de cada morte (mensagens do chat são ignoradas).
- **Sessão**: tempo por ato e por área (aba Agora → Sessão; botão Zerar).
- **Agora**: "Você está no nível X em <área>, próximo objetivo: …".

### Códigos de área aprendidos

Cada área do log vem com um código (`G1_14`, `G4_1`…). Quando aparece um código que a build não tem, o app
procura o nome da área (como está no log, em português) na rota da build e, se achar, guarda o par em
`aprendidos.json`; daí em diante usa esse código (ele vale mais que o prefixo `G4_` para achar o ato).
Não há leitura extra: é o mesmo acompanhamento do Client.txt. Esconderijos e mapas são ignorados.

Em **⚙ → Códigos de área**:
- confirmações: os códigos marcados como suposição na build (`codigos_supostos`, ex.: G1_15) e se cada prefixo
  `G1_`…`G6_` é mesmo do ato certo (✓ confirmado, … ainda não visto, ⚠ diferente);
- **Desconhecidos**: nomes que não bateram com nada; escolha a área e clique em **Associar** (ou **Ignorar**);
- **Exportar códigos aprendidos**: copia o `"codigos"` completo de cada ato para você colar no JSON da build.

### Personagem acompanhado

O Client.txt é um só para todos os personagens. Em **⚙ → Personagem acompanhado** aparecem os nomes achados
no log, com classe e último nível. No **Automático** (padrão), o app segue o último personagem da classe da build
(`classes_log`, ex.: Shadow/Sombra) que subiu de nível; você pode fixar outro. Nível e mortes de outros
personagens nunca entram. Se o nível estiver mais de 15 acima ou abaixo do nível da área, aparece
"⚠ nível parece errado, confira o personagem em ⚙".

### O arquivo certo

Em **⚙ → Detecção de área** aparecem o caminho, a data da última modificação e a última linha lida. O app lê
o arquivo mesmo aberto pelo jogo e o reabre se ele for zerado ou trocado. Se o PoE 2 estiver aberto e o arquivo
não mudar por mais de 2 minutos, avisa "este Client.txt não está sendo atualizado" e sugere outros Client.txt
(Steam e versão independente) com a data de cada um.

### Missões marcadas pelas falas de NPC

As falas de NPC também vão para o Client.txt (`Leitis: <<set:…>>Nos ajude!`). Quando um NPC fala na área
de um objetivo que cita o nome dele (ou na cidade do ato), o objetivo é marcado com **✓ automático**; o botão
**desfazer** desmarca e impede que ele seja marcado de novo sozinho. Chat de jogadores é ignorado.
Na build: `npcs` (nomes PT/EN e, se precisar, `atos`), `cidade` em cada ato e `"auto": false` num item
que não deve ser marcado assim.

## Abas automáticas do overlay

O overlay tem as abas **Agora · Inventário · Gemas · Árvore**. Quando você abre um painel no jogo (padrão: **I**
inventário, **G** habilidades/gemas, **P** árvore), o overlay vai para a aba dele; quando fecha, volta para a anterior.

- **Inventário**: cada espaço com o item marcado (Ctrl+Shift+E), a nota e "procure: …" pelos pesos da build. O
  espaço mais fraco e as resistências abaixo de 75% ficam em vermelho.
- **Gemas**: ordem de montar (gema → suportes, com o set) e os grupos "já pode usar", "próxima a liberar" e
  "mais tarde". Também mostra em qual gema usar a próxima Uncut Gem (`gemas.ordem_leveling`, com "✓ peguei").
- **Árvore**: nós e notáveis da build em ordem (este guia ainda não tem notáveis) e as dicas.

Em **⚙ → Abas automáticas**:
- liga e desliga a função;
- grava a sua tecla com o botão "apertar a tecla";
- **calibra** cada painel: com ele fechado, clique em calibrar e aperte a tecla duas vezes no jogo.

Como funciona:
- o app só escuta essas teclas com o PoE 2 em foco, sem bloquear nem reenviar;
- com calibração, a cada tecla dos painéis, Esc, espaço ou clique fora do painel, ele tira **um** print pequeno
  da faixa do título e confere se o painel abriu (nunca em loop);
- sem calibração, a tecla alterna a aba e Esc volta para Agora;
- no Modo jogo, as abas automáticas podem ser pausadas.

## Itens: Ctrl+C no jogo

Passe o mouse num item no PoE 2 e aperte **Ctrl+C**. Aparece uma seta perto do cursor (some em 4 s ou
quando você mexe bastante o mouse; não pega cliques nem tira o foco do jogo):

- **↑ verde**: mais de 10% melhor que o equipado no mesmo espaço;
- **↓ vermelho**: mais de 10% pior;
- **= cinza**: parecido;
- **✕ laranja**: não serve (arma que não é adaga) ou falta nível/atributo, dizendo quanto falta.

Embaixo vêm até 3 linhas do que muda (ex.: `+12 dano físico`, `−18% res. fogo (fica 57%)`).
Anéis comparam com o pior dos dois. Para o app saber o que você usa, copie cada item equipado e aperte
**Ctrl+Shift+E** (fica salvo em `equipados.json`). Lista, remoção e um campo para testar texto de item
ficam na aba **Equipamento**.

- O app só olha o clipboard quando a janela em foco é o PoE 2, uma vez por Ctrl+C seu (sem polling).
- Pesos: seção `pesosItens` da build, editável na aba **Equipamento → Pesos dos itens**
  (suas mudanças ficam no `config.json`; "Voltar aos da build" desfaz).
  Resistências só contam até 75%; raridade vale menos depois do nível 40.
- Em **⚙ → Itens**: limite do ↑/↓ (%), duração da seta, nível manual, seus atributos (For/Des/Int, para o
  aviso de falta de atributo) e resistências vindas de outras fontes (árvore, amuleto…).

## Leitura de tela (opcional)

**Ctrl+Shift+S** (ou ⚙ → Ler agora) tira um print **só da janela do PoE 2** (faixa direita, onde fica a lista
de missões), passa pelo OCR do próprio Windows (offline) e marca os objetivos que aparecem como
concluídos. Nunca roda sozinho nem em loop. O resultado aparece na aba Agora, com **Desfazer**.
O OCR usa os idiomas instalados no Windows (português já vem no Windows em PT-BR).

## Modo jogo

**⚙ → Modo jogo** pausa tudo, exceto o Client.txt e o Ctrl+C: desliga o servidor do celular e bloqueia
a leitura de tela.

## API oficial da GGG

Não incluída: a GGG não está aceitando registro de novos aplicativos no momento
(pathofexile.com/developer/docs), e sem isso não existe login OAuth. Os itens equipados são informados
com Ctrl+C + Ctrl+Shift+E.

### Onde ficam os dados

`%APPDATA%\com.poe2build.app\`
- `config.json`: caminho do Client.txt, fundo do overlay (`ov_transparente`, `ov_fundo`, `ov_texto`,
  `ov_fundo_mouse`), posição e
  tamanho das janelas, atalhos (`atalho_*`).
- `progresso.json`: suas caixinhas marcadas (por build).
- `equipados.json`: texto dos itens que você marcou como equipados.
- `aprendidos.json`: códigos de área aprendidos do Client.txt e os desconhecidos.
- `builds\`: suas builds (têm prioridade sobre as que vêm com o app).
- `icons\`: ícones extras (têm prioridade sobre os que vêm com o app).

## Adicionar uma build nova

1. Copie `builds/shadow-adagas.json` com outro nome e troque o `"id"` (ex.: `"ranger-arco"`).
2. Edite o conteúdo. Ponha o arquivo em `%APPDATA%\com.poe2build.app\builds\`
   (botão **⚙ → Abrir pasta de builds**) e clique em **Recarregar**. Não precisa mexer no código.

Formato resumido:

```jsonc
{
  "id": "ranger-arco", "nome": "Ranger · Deadeye — Arco", "classe_ascendencia": "Deadeye",
  "resumo": "Texto com **negrito**, [[Lightning Arrow]] (ícone + nome), [[Ruby Charm|Rubi]] (ícone + rótulo) e {{Clearfell}} (nome do jogo).",
  "nomes": { "Lightning Arrow": { "pt": "Flecha de Raio", "en": "Lightning Arrow" },   // nome PT/EN de cada nome do jogo
             "Small Soul Core": { "pt": "...", "en": "...", "pt_plural": "...", "en_plural": "..." } },  // plural: só se for oficial
  // qualquer texto pode ser "só PT" ou { "pt": "...", "en": "..." } (o modo English usa o "en")
  "icones": { "Lightning Arrow": { "tipo": "gema" }, "Ruby Charm": { "tipo": "charm" } },
  "atos": [
    { "id": "ato1", "nome": "Ato 1",
      "areas": ["Clearfell", "The Grelwood"],           // nomes como aparecem no Client.txt (PT ou EN)
      "codigos": { "G1_4": "The Grelwood" },              // código da área no log -> nome acima
      "codigos_supostos": ["G1_15"],                       // códigos ainda não confirmados (aparecem no ⚙)
      "secoes": [
        { "id": "rota", "titulo": "Rota", "tipo": "checklist",   // ou "lista" / "ordenada"
          "itens": [ { "id": "beira", "texto": "Mate a Beira", "areas": ["Clearfell"] } ] }
      ] }
  ],
  "gemas": { "habilidades": [ { "nome": "Lightning Arrow", "suportes": ["Brutality I"], "set": "Set 1" } ],
             "espirito": [ { "nome": "Wind Dancer", "custo": 30, "texto": "evasão" } ],
             "overlay": ["Lightning Arrow"],
             // opcional: "descricao" (1 linha) e "funcao" (para que serve) em cada habilidade,
             // e "suportes_info": { "Brutality I": { "descricao": "..." } } — aparecem na seta ▸ das Gemas atuais
             "niveis": { "Lightning Arrow": 1, "Brutality I": 1 },      // nível em que a gema libera
             // etapas da tela Gemas: "atos" ou "nivel" dizem quando a etapa é a atual;
             // "igual_a" repete outra etapa; "todas": true lista todas as habilidades
             "etapas": [ { "id": "ato1", "titulo": "Ato 1", "atos": [1],
                           "habilidades": [ { "nome": "Lightning Arrow", "quando": "logo no começo" } ] } ] },
  "ascendencia": { "ordem": [ { "pontos": "1–2", "nos": ["Nome do nó"], "texto": "...", "fixo": true } ], "alerta": "", "defesas": [] },
  "arvore": { "pontos": "", "dicas": [], "notaveis": [] },
  "equipamento": { "grupos": [ { "titulo": "Dano", "itens": [ { "texto": "...", "icones": ["Ring"] } ] } ] },
  "rotacao": { "combos": [ { "titulo": "Chefes", "passos": ["Skill A", "Skill B"] } ], "mecanica": [] },
  "novidades": { "secoes": [ { "titulo": "...", "itens": ["..."] } ] },
  "pesosItens": { "niveis": { "muito_alto": 4, "alto": 3, "medio": 2, "baixo": 1 }, "armas_principais": ["adaga"],
                  "stats": { "vel_mov": { "peso": "alto", "unidade": 10, "espacos": ["botas"] },
                             "res_fogo": { "peso": "alto", "unidade": 10, "teto": 75 } } },
  "classes_log": ["Ranger", "Caçadora"],      // nomes da classe no log (escolha automática do personagem)
  "npcs": [ { "nomes": ["Una"] }, { "nomes": ["Asala"], "atos": [2] } ],   // falas que marcam objetivos
  "metas_de_nivel": [ { "ato": 5, "chefe_final": "Lumerius", "nivel_sugerido": "59-61" } ],  // aviso ao subir de nível
  "faltando": ["o que ainda falta preencher"]
}
```

- `{{Nome}}` e `[[Nome]]` usam a chave em inglês de `"nomes"` e aparecem no idioma escolhido em ⚙ → Idioma.
  Nome sem entrada em `"nomes"` aparece como está escrito.
- `areas` num item faz ele ser destacado (📍) quando você entra nessa área; `areas` no ato faz o app trocar
  sozinho para o ato certo. Se o nome não bater, o app ainda usa o código da área do log (`G2_…` = Ato 2).
- `tipo` em `icones`: `gema`, `suporte`, `espirito` (64 px), `no`, `keystone`, `charm`, `frasco`, `item` (48 px).
  Opcional: `"pagina"` (nome da página no poe2db), `"busca"` (nome exato do nó) ou `"url"` (link direto da imagem).
- Ícone que não existir vira um quadrado com a inicial; nada quebra.

## Atualizar a tabela de ids do poe2db

```bat
python scripts\tabela-ids-poe2db.py <pasta-de-cache> assets\ids-poe2db.json builds
```

Baixa as listas de gemas e de notáveis do poe2db (us e pt), com 4 pedidos por vez, e a página de cada uma para
achar o id interno. Os notáveis do início de classe (ex.: Nimble Hands) não estão na lista do poe2db; o script
procura os que as builds citam. As páginas ficam na pasta de cache, então dá para retomar.

## Atualizar ou baixar ícones

Precisa de Python 3.9+ (o script instala o Pillow se faltar). Os ícones vêm do poe2db.tw e são baixados uma vez só.

```bat
scripts\baixar-imagens.bat --instalado   :: para o app já instalado (salva em %APPDATA%\...\icons)
scripts\baixar-imagens.bat               :: para o código-fonte (assets\icons, entra no próximo instalador)
scripts\baixar-imagens.bat --forcar      :: baixa de novo os que já existem
```

O script lê o dicionário `icones` de todas as builds e mostra no fim quais não achou.

## Compilar do código

Requisitos: Rust (rustup, toolchain MSVC), Visual Studio Build Tools (C++), Node.js e o WebView2 (já vem no Windows 10/11).

```bat
npm install
npm run dev      :: abre em modo desenvolvimento
npm run build    :: gera os instaladores em <target>\release\bundle\
```

A pasta de compilação fica fora do OneDrive (`src-tauri\.cargo\config.toml`).

### Testes

```bat
cd src-tauri && cargo test
:: idioma no app de verdade (4 modos, troca sem reiniciar, busca PT/EN, overlay e seta).
:: Use pastas de teste: o script nunca usa os dados de quem usa o app.
node tests\idioma-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste> [pasta-dos-prints]
:: etapas do guia e leitor de .build: escreve área e nível num Client.txt falso dentro da pasta de teste
node tests\etapas-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste> <pasta-com-.build> [pasta-dos-prints]
:: fundo do overlay e atalhos (teclas e mouse só via CDP, nada vai ao sistema); os prints do overlay saem com
:: fundo transparente e o script de prints os põe sobre uma cena escura e uma clara
node tests\atalhos-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste> [pasta-dos-prints]
:: opção "Fundo transparente": desligada, liga, "Reiniciar agora" e confere as flags do WebView2
node tests\transparente-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste>
python scripts\prints-fundo.py <pasta-dos-prints> docs\prints [print-escuro-do-jogo] [print-claro-do-jogo]
```

## Regras de uso

O app só usa: o `Client.txt` (lido pelo fim, a cada 1,5 s), o clipboard (uma leitura por Ctrl+C seu, só com o
PoE 2 em foco) um print da janela do jogo quando você aperta Ctrl+Shift+S e, nas abas automáticas, a escuta das
teclas dos painéis (sem bloquear nem reenviar) com um print pequeno da faixa do título por tecla apertada. Não lê memória do jogo, não injeta
DLL, não captura rede e não envia teclas nem cliques para o jogo. Isso segue a política da GGG para ferramentas
de terceiros ("ler a tela ou o clipboard só uma vez por tecla apertada manualmente"). O servidor para celular vem
desligado e só funciona na rede local.
