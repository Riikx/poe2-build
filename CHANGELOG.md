# Versões

O que mudou em cada versão do PoE2 Build. A mais nova fica em cima.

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
