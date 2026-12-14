# PoE2 Build — instruções para o Claude

## Idioma
Sempre responda, escreva relatórios, CHANGELOG, notas de Release, README e mensagens de commit em português do Brasil.

## Regras do projeto
- Não ler memória do jogo, não injetar DLL, não capturar rede e não enviar teclas/cliques ao jogo. Só Client.txt,
  clipboard, API oficial e print sob comando.
- Internet: só 3 exceções (1.8.0): verificar o guia na Mobalytics (só com clique), instalar/atualizar o filtro
  de loot (só com clique) e consultar a última Release do GitHub (ao abrir, no máximo 1x por dia). As três ficam
  sempre visíveis em ⚙ e podem ser desligadas, nunca rodam com o PoE 2 em foco e nunca enviam dados do usuário.
- Token criptografado localmente, nunca a senha.
- Consumo baixo (~50–60 MB, 0% CPU parado). Medir antes/depois em cada versão.
- Nada inventado: texto vem do JSON da build ou da detecção; o que falta aparece como "não informado no guia".
- Testes nunca usam a pasta de dados do usuário (use `POE2BUILD_DADOS` e `WEBVIEW2_USER_DATA_FOLDER` próprios).
- `cargo` roda de dentro de `src-tauri`; `npx tauri build` da raiz.
- Cada versão: CHANGELOG, tag e Release no GitHub com os instaladores.

## Contexto completo
Antes de começar qualquer tarefa, leia `docs/CONTEXTO-CLAUDE.md`: decisões, armadilhas já resolvidas,
como testar e medir, e o que o usuário espera em cada versão.
