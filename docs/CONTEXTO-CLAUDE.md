# Contexto para o Claude

Leia antes de qualquer tarefa. Resume as regras, as decisões já tomadas, as armadilhas que já custaram tempo, como
testar e medir, e como lançar uma versão. Quando algo aqui mudar, atualize este arquivo no mesmo commit.

## Regras do projeto

- **Idioma:** respostas, relatórios, CHANGELOG, notas de Release, README e mensagens de commit em português do
  Brasil.
- **O que o app pode ler:** só o `Client.txt` (pelo fim, a cada 1,5 s), o clipboard (uma leitura por Ctrl+C, só
  com o PoE 2 em foco), a API oficial da GGG (opcional) e prints sob comando:
  - Ctrl+Shift+S;
  - a faixa do título dos painéis, um print por tecla apertada, nas abas automáticas.
- **O que o app nunca faz:** ler a memória do jogo, injetar DLL, capturar a rede, enviar teclas ou cliques ao
  jogo. Isso segue a política da GGG para ferramentas de terceiros: ler a tela ou o clipboard só uma vez por tecla
  apertada manualmente.
- **Token da API:** criptografado no PC, nunca a senha.
- **Nada inventado:** todo texto vem do JSON da build ou da detecção. O que falta aparece como "não informado no
  guia", e nomes sem tradução oficial entram em "Dados que faltam".
- **Consumo:** cerca de 50–60 MB e 0% de CPU parado. Meça antes e depois em toda versão (ver "Como medir").
- **Testes:** nunca usam a pasta de dados do usuário (`%APPDATA%\com.poe2build.app\`) nem o perfil do WebView2
  dele. Sempre `POE2BUILD_DADOS` e `WEBVIEW2_USER_DATA_FOLDER` apontando para pastas de teste.
- **Onde trabalhar:** só no clone do repositório oficial (`Riikx/poe2-build`), nunca numa cópia sem `.git`.

### As 3 exceções de internet (1.8.0)

Até a 1.7.2 o app não usava a internet enquanto roda (só a API da GGG, opcional). A 1.8.0 abre três exceções,
aprovadas pelo usuário com estas condições:

| Exceção | Quando roda | Para onde vai |
|---|---|---|
| Verificar atualização do guia | só com clique em ⚙ → Builds | página da build na Mobalytics |
| Instalar / atualizar o filtro de loot | só com clique em ⚙ → Filtro de loot | a mesma página (campo `lootFilter`) |
| Verificar versão nova do app | ao abrir, no máximo 1 vez por dia | API de Releases do GitHub (`Riikx/poe2-build`) |

Condições que valem para as três:
- sempre visíveis em ⚙, com opção de desligar;
- nenhuma roda com o PoE 2 em foco (conferir com `clip::jogo_em_foco()` antes de sair para a rede);
- nenhuma envia dados do usuário: só um GET simples, sem caminhos, personagem, progresso, itens ou configuração;
- se falhar (sem rede, repositório privado), não mostra erro: só registra "não foi possível verificar" no ⚙.

## Decisões já tomadas e por quê

### Tauri + WebView2, e não Electron
O alvo é ~50–60 MB e 0% de CPU parado, rodando ao lado do jogo. O Electron traz um Chromium inteiro por app
(centenas de MB). O Tauri usa o WebView2 que já vem no Windows 10/11, e o backend em Rust fica com ~5 MB. A
interface é JS puro, sem framework, pelo mesmo motivo. As fontes vão embutidas (`ui/fonts/`, licença OFL) e não há
animações nem blur.

### Fundo transparente e o custo na GPU (1.7.1 e 1.7.2)
- Para o jogo aparecer por trás do overlay, o WebView2 precisa compor a página pela placa de vídeo. Com a
  composição desligada (`--disable-gpu --disable-gpu-compositing`, o modo da 1.7.0), o fundo não fica
  transparente.
- Das combinações testadas, a mais leve foi `--in-process-gpu --disable-gpu-rasterization`: sem processo extra de
  GPU e sem rasterizar na placa. Custa cerca de +10 MB no overlay e +15 MB na janela completa.
- Por isso, desde a 1.7.2, é a opção **⚙ → Overlay → Fundo transparente** (ligada por padrão):
  - desligada, volta às flags da 1.7.0, com fundo sólido e a memória da 1.7.0;
  - as flags só valem ao abrir o app, então trocar a opção mostra "Reiniciar agora".
- A janela é criada pelo código (`criar_janela` em `main.rs`), não pelo `tauri.conf.json` (`create: false`), para
  escolher as flags e a transparência na abertura. As flags não podem acumular entre reinícios (há teste).
- A GPU do app parado fica em 0% nos dois modos. O custo de compor a tela aparece no `dwm.exe`, que varia muito com
  o resto da tela. Ver a tabela da 1.7.2 no CHANGELOG.

### Clipboard só com o jogo em foco
- O app registra `AddClipboardFormatListener` e só lê quando chega `WM_CLIPBOARDUPDATE` **com o PoE 2 em foco**
  (classe `POEWindowClass` ou título começando com "Path of Exile"). Lê 60 ms depois do aviso, para não disputar o
  clipboard com quem copiou, e só segue se o texto parece um item (`itens::parece_item`).
- Não há polling. Isso cumpre a regra "uma leitura por tecla apertada" e evita ler senhas e textos copiados em
  outros programas.
- O gancho de teclado das abas automáticas segue a mesma regra: só olha as teclas com o jogo em foco, ignora tecla
  segurada e combinações com Ctrl/Alt, e não bloqueia nem reenvia nada.

### Etapas do guia por nível, e "Mapas" pelo código de área (1.8.0)
- O guia v2 (`build-mobalytics-v2.json`) troca as 4 etapas por ato (Atos 1-2 … 4-5+) por etapas por **nível**:

  | Etapa | Níveis |
  |---|---|
  | 1 | 1–21 |
  | 2 | 22–40 |
  | 3 | 41 até os mapas (`niveis: [41, null]`) |
  | 4 | Mapas (`niveis: [null, null]`) |

- `etapas::indice` escolhe pelo nível quando toda etapa tem `niveis`, senão pelo ato. O `etapaGuiaIdx()` da
  interface repete a mesma regra e precisa aceitar `null`.
- **Mapas** não tem faixa de nível. A etapa vale a partir da primeira vez que o personagem acompanhado entra numa
  área de código `Map…`. Isso fica salvo no progresso, para não voltar à etapa 3 ao reabrir o app.
- A aba Gemas tem um seletor manual de etapa com a opção "Automático", para corrigir se a detecção errar.
- Ao trocar de etapa, a tela mostra o campo `mudancas`. A Árvore mostra `notaveis_novos`.
- Conversões no arquivo v2:
  - slugs (`fire-attunement`, `eternal-flame-ii`…) viram nomes do poe2db;
  - a posição na lista é a prioridade;
  - nome sem PT oficial aparece em inglês e entra em "Dados que faltam";
  - no modo English, `mudancas` é gerado a partir dos dados.

### .build antigos x guia v2
- Os `.build` do zip da Mobalytics são da versão **antiga** do guia (etapas "Acts 1-2" … "4-5+"); a própria
  `observacoes` do v2 diz isso.
- Se forem importados junto com o guia v2, o app avisa que são de uma versão antiga e não troca as etapas por nível
  pelas etapas por ato.
- A junção é por `arquivo_build` (`etapas::mesclar_etapa`).
- As fontes antigas (`atos-2-6.json`, `build-completa-mobalytics.json`, `poe2-build.html`) ficam em `fontes/`, só
  como histórico. O app não lê nenhuma delas.

## Armadilhas conhecidas

- **CSP bloqueando arquivos locais.** Na 1.6.0, a CSP tinha `connect-src` sem `'self'` e a interface não
  conseguia ler os próprios JSON (`ui/i18n/*.json`). Só o teste e2e pegou. Ao mexer na CSP do `tauri.conf.json`,
  rode os e2e. Para a 1.8.0, as chamadas de internet saem pelo Rust, não pelo `fetch` da página, para a CSP
  continuar fechada.
- **Client.txt compartilhado entre personagens.** O log mistura todos os personagens da conta. Nível e mortes vêm
  só do personagem acompanhado (`classes_log`, Automático ou fixo em ⚙). Antes da 1.3.0 valia o último "chegou ao
  nível" de qualquer personagem. Também:
  - o arquivo é aberto com compartilhamento total, porque o jogo está escrevendo nele;
  - ele é reaberto quando é zerado ou trocado;
  - há o aviso "este Client.txt não está sendo atualizado" após 2 min com o jogo aberto.
- **Client.txt falso de teste.** Os testes e2e escrevem área e nível num `Client.txt` dentro da **pasta de
  teste**, e a config de teste aponta para ele. Nunca aponte um teste para o `Client.txt` real.
  - Variáveis de teste: `POE2BUILD_FINGIR_JOGO`, `POE2BUILD_QUALQUER_JANELA` (qualquer janela conta como o jogo
    em foco) e `POE2BUILD_OCR_JANELA`.
  - Os testes Rust usam um log falso de dois personagens: um antigo de nível 57 e um Shadow recente de nível 14.
- **Clipboard de outros programas.** O Windows avisa toda cópia de qualquer programa, e o clipboard pode estar
  aberto por quem copiou.
  - Só leia com o jogo em foco.
  - Espere ~60 ms após o aviso.
  - Tente abrir algumas vezes (`OpenClipboard` pode falhar) e descarte o que não parece item.
  - Nos testes, use `POE2BUILD_QUALQUER_JANELA`: os e2e disparam tudo por CDP, nada vai ao teclado real.
- **LF x CRLF.** O repositório no Windows sai com CRLF (`core.autocrlf`). Cópias fora do git podem estar em LF.
  - Para comparar pastas, ignore o fim de linha, senão todo arquivo de texto parece diferente.
  - Código que lê JSON ou texto não pode depender do fim de linha.
- **Prints do OneDrive só na nuvem.** Os prints do jogo deste PC estavam no OneDrive como arquivos só na nuvem; com
  o OneDrive fechado eles não abrem.
  - As cenas escura e clara dos prints do overlay são geradas por `scripts/prints-fundo.py`, sem arte do jogo. O
    script aceita prints do jogo para refazê-las.
  - A pasta de compilação também deve ficar fora do OneDrive. Numa máquina com Documentos no OneDrive, use um
    `src-tauri\.cargo\config.toml` local (está no `.gitignore`) com `target-dir` fora dele.
- **PATH no PowerShell.** Depois de instalar algo pelo winget, o PATH da sessão não atualiza. Comece os comandos
  com
  `$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')`.
- **Processos de teste.** Feche só o `poe2-build.exe` do caminho que o teste abriu (os e2e filtram por
  `ExecutablePath`). Nunca derrube o app do usuário.

## Como testar

```bat
:: da pasta src-tauri
cargo test

:: da raiz, com o exe de release e pastas de teste (fora de %APPDATA%\com.poe2build.app)
node tests\idioma-e2e.mjs       <exe> <dados-teste> <webview2-teste> [pasta-dos-prints]
node tests\etapas-e2e.mjs       <exe> <dados-teste> <webview2-teste> <pasta-com-.build> [pasta-dos-prints]
node tests\atalhos-e2e.mjs      <exe> <dados-teste> <webview2-teste> [pasta-dos-prints]
node tests\transparente-e2e.mjs <exe> <dados-teste> <webview2-teste>
python scripts\prints-fundo.py <pasta-dos-prints> docs\prints [print-escuro-do-jogo] [print-claro-do-jogo]
```

- O exe fica em `src-tauri\target\release\poe2-build.exe`, ou no `target-dir` do `.cargo\config.toml`.
- Os e2e abrem o app com `POE2BUILD_DADOS`, `WEBVIEW2_USER_DATA_FOLDER` e
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<porta>`. Eles conversam com a página pelo CDP e
  chamam `invoke` do Tauri. Cliques e teclas são eventos do CDP dentro da página, nunca do sistema.
- Cada e2e apaga e recria `config.json`, `progresso.json`, `equipados.json` e `aprendidos.json` **da pasta de
  teste** no começo.
- Use pastas de teste no scratchpad ou em `%TEMP%`, por exemplo `%TEMP%\poe2build-teste\dados` e
  `%TEMP%\poe2build-teste\wv2`.
- Prints novos vão para `docs/prints/`, com nomes que dizem o que mostram.
- Contagem atual (1.7.2): `cargo test` 73, `idioma-e2e` 77, `etapas-e2e` 47, `atalhos-e2e` 43,
  `transparente-e2e` 14.

## Como medir memória, CPU e GPU

O mesmo método das versões anteriores, para os números serem comparáveis:

- **Build de release**, mesmos dados de teste, nunca a pasta do usuário.
- **Alternando as versões** (anterior, nova, anterior, nova): pelo menos 2 rodadas de cada.
- **Telas medidas:**
  - overlay;
  - janela completa na aba Agora;
  - qualquer tela nova ou mudada na versão.
- **Duração:**
  - 30 s parado;
  - 30 s trocando de aba a cada 2 s, quando a versão mexe em desenho ou GPU.
- **Memória:** memória privada (como na coluna "Memória" do Gerenciador de Tarefas), somando o `poe2-build.exe` e
  todos os `msedgewebview2.exe` da pasta de WebView2 de teste. Para separar, anote também o processo do app e o
  renderer (página).
- **CPU:** tempo de CPU somado desses processos durante os 30 s (ex.: "0–0,09 s em 30 s").
- **GPU:** contadores `\GPU Engine(*)\Utilization Percentage` dos PIDs do app e do WebView2, no motor mais ocupado
  de cada amostra, como o Gerenciador. O `dwm.exe` também, medido sem o app antes e depois de cada modo.

Esboço em PowerShell, com o app de teste já aberto:

```powershell
$exe = 'C:\caminho\do\exe\de\teste\poe2-build.exe'
$wv2 = 'poe2build-teste\wv2'   # trecho do caminho da pasta de WebView2 de teste
function Get-PidsTeste {
  @((Get-CimInstance Win32_Process -Filter "Name='poe2-build.exe'" | Where-Object { $_.ExecutablePath -eq $exe }).ProcessId) +
  @((Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like "*$wv2*" }).ProcessId)
}
$ids = Get-PidsTeste
$cpu0 = (Get-Process -Id $ids | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
Start-Sleep 30
$cpu1 = (Get-Process -Id $ids | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
$mem = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } |
  Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
'{0:N0} MB em {1} processos; CPU {2:N2} s em 30 s' -f $mem, $ids.Count, ($cpu1 - $cpu0)
```

Os números entram no CHANGELOG da versão numa tabela "Consumo", com o método numa linha. Se subir, explique de
onde veio (ver 1.7.0 e 1.7.1).

## Como lançar uma versão

1. **Versão em 3 lugares:** `package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`. Depois rode
   `cargo test` para atualizar o `Cargo.lock`.
2. **CHANGELOG.md** em português, com a versão nova em cima: `## X.Y.Z — DD/MM/AAAA`, uma linha de resumo e as
   seções do que mudou, Testes e Consumo. Atualize o README se mudou algo de uso, regra ou instalação.
3. **Testes:** `cargo test` (de `src-tauri`) e todos os e2e com pastas de teste. Prints em `docs/prints/`.
4. **Compilar:** `npx tauri build` **da raiz**. Saem:
   - `bundle\nsis\PoE2 Build_X.Y.Z_x64-setup.exe`;
   - `bundle\msi\PoE2 Build_X.Y.Z_x64_pt-BR.msi`.

   Desde a 1.8.0 sai também o zip portátil `PoE2-Build-Portatil-X.Y.Z.zip` (exe + `LEIAME.txt`).
5. **Medir** o consumo (seção acima) e pôr no CHANGELOG.
6. **Commit** em português: `X.Y.Z: resumo curto`. Autor `Riikx` com o e-mail noreply do GitHub, como nos commits
   anteriores.
7. **Tag e push:** `git tag vX.Y.Z` e `git push origin main --tags`.
8. **Release:**

   ```
   gh release create vX.Y.Z "<setup.exe>" "<.msi>" ["<zip portátil>"] --title "PoE2 Build X.Y.Z" --notes-file <notas.md>
   ```

   As notas são a seção da versão no CHANGELOG, sem o título. O GitHub troca espaços por pontos no nome dos
   arquivos (`PoE2.Build_1.7.2_x64-setup.exe`), e isso é esperado.
