// Teste de ponta a ponta do fundo transparente do overlay e da tela de atalhos (1.7.1), no app de verdade
// (WebView2 via CDP).
//
// uso: node tests/atalhos-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste> [pasta-dos-prints]
//
// Nunca usa a pasta de dados de quem usa o app (POE2BUILD_DADOS e WEBVIEW2_USER_DATA_FOLDER vêm dos
// argumentos). As teclas e o mouse são eventos do CDP, entregues só à página do app: nada vai ao sistema.
// Os prints do overlay saem com fundo transparente (PNG com alfa): scripts/prints-fundo.py os põe
// sobre um fundo escuro e um claro.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, dados, wv2, prints] = process.argv.slice(2);
if (!exe || !dados || !wv2) {
  console.error('uso: node tests/atalhos-e2e.mjs <exe> <pasta-dados> <pasta-wv2> [pasta-prints]');
  process.exit(2);
}
const raiz = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, '$1')), '..');
const PT = JSON.parse(fs.readFileSync(path.join(raiz, 'ui/i18n/pt-BR.json'), 'utf8'));
const EN = JSON.parse(fs.readFileSync(path.join(raiz, 'ui/i18n/en.json'), 'utf8'));
const PORTA = 9343;
const espera = (ms) => new Promise((r) => setTimeout(r, ms));

// ---- pasta de teste limpa; config antiga (1.7.0) com "opacidade" para testar a migração
for (const f of ['config.json', 'progresso.json', 'equipados.json', 'aprendidos.json']) fs.rmSync(path.join(dados, f), { force: true });
fs.mkdirSync(dados, { recursive: true });
const log = path.join(dados, 'Client.txt');
const hora = () => '2026/12/13 10:00:00 1 abc';
fs.writeFileSync(log, `${hora()} [INFO Client 1] : Teste (Shadow) is now level 10\n${hora()} [DEBUG Client 1] Generating level 10 area "G1_2" with seed 1\n${hora()} [INFO Client 1] : You have entered Clearfell.\n`);
const cfgArq = path.join(dados, 'config.json');
fs.writeFileSync(cfgArq, JSON.stringify({ idioma: 'misto', aba: 'agora', modo: 'overlay', opacidade: 0.4, build: 'shadow-adagas', client_txt: log, paineis: { ligado: false }, geo_overlay: { x: 60, y: 60, w: 380, h: 520 } }, null, 2));
const lerCfg = () => JSON.parse(fs.readFileSync(cfgArq, 'utf8'));

const proc = spawn(exe, [], {
  env: { ...process.env, POE2BUILD_DADOS: dados, WEBVIEW2_USER_DATA_FOLDER: wv2, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORTA}` },
  stdio: process.env.E2E_LOG ? 'inherit' : 'ignore',
});

let falhas = 0, oks = 0;
const confere = (cond, msg) => { if (cond) { oks++; console.log('  ok  ' + msg); } else { falhas++; console.log('  FALHOU  ' + msg); } };

let ws, seq = 0;
const pend = new Map();
function cdp(method, params = {}) {
  const id = ++seq;
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((res, rej) => pend.set(id, { res, rej }));
}
async function ev(expr) {
  const r = await cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
  return r.result.value;
}
async function ate(cond, ms = 8000) {
  const fim = Date.now() + ms;
  while (Date.now() < fim) { if (await ev(cond).catch(() => false)) return true; await espera(150); }
  return false;
}
const inv = (cmd, args = {}) => ev(`window.__TAURI__.core.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const clicar = (sel) => ev(`document.querySelector(${JSON.stringify(sel)}).click()`);
// alfa do fundo de um elemento (rgba(...) -> último número)
const alfa = (sel) => ev(`(() => { const m = getComputedStyle(document.querySelector(${JSON.stringify(sel)})).backgroundColor.match(/[\\d.]+/g); return m.length > 3 ? +m[3] : 1; })()`);
// tecla só para a página (CDP), com modificadores: Alt=1, Ctrl=2, Meta=4, Shift=8
const VK = { Escape: 27, Space: 32 };
async function tecla(combo) {
  const ps = combo.split('+');
  const k = ps.pop();
  const mods = (ps.includes('Alt') ? 1 : 0) | (ps.includes('Ctrl') ? 2 : 0) | (ps.includes('Shift') ? 8 : 0);
  const code = /^[A-Z]$/.test(k) ? 'Key' + k : /^\d$/.test(k) ? 'Digit' + k : k;
  const key = /^[A-Z]$/.test(k) ? (mods & 8 ? k : k.toLowerCase()) : k;
  const vk = VK[k] || k.toUpperCase().charCodeAt(0);
  for (const type of ['rawKeyDown', 'keyUp']) await cdp('Input.dispatchKeyEvent', { type, modifiers: mods, key, code, windowsVirtualKeyCode: vk });
  await espera(350);
}
async function mouse(x, y) { await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y }); await espera(200); }
async function print(nome, transparente) {
  if (!prints) return;
  fs.mkdirSync(prints, { recursive: true });
  if (transparente) await cdp('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
  const r = await cdp('Page.captureScreenshot', { format: 'png' });
  if (transparente) await cdp('Emulation.setDefaultBackgroundColorOverride', {});
  fs.writeFileSync(path.join(prints, nome), Buffer.from(r.data, 'base64'));
  console.log('  print ' + path.join(prints, nome));
}
const linhaAtalho = (txt) => ev(`[...document.querySelectorAll('#conteudo table.atalhos tr')].find((tr) => tr.innerText.includes(${JSON.stringify(txt)}))?.innerText || ''`);

try {
  let alvo;
  for (let i = 0; i < 160 && !alvo; i++) {
    await espera(250);
    try { alvo = (await (await fetch(`http://127.0.0.1:${PORTA}/json/list`)).json()).find((x) => x.type === 'page'); } catch (_) { /* abrindo */ }
  }
  if (!alvo) throw new Error('WebView2 não abriu a porta de depuração');
  ws = new WebSocket(alvo.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); const p = pend.get(d.id); if (p) { pend.delete(d.id); d.error ? p.rej(new Error(d.error.message)) : p.res(d.result); } };
  if (!(await ate(`document.querySelector('#ov-corpo')?.innerText.length > 50`, 15000))) throw new Error('o overlay não carregou');
  await ev(`document.dispatchEvent(new Event('poe2-teste')); window.S = window.__POE2_TESTE__.S; true`);

  // ---- fundo do overlay
  console.log('fundo do overlay');
  confere(lerCfg().ov_fundo === 40 && !('opacidade' in lerCfg()) || (await ev(`S.est.config.ov_fundo`)) === 40, 'opacidade antiga 0.4 virou Fundo 40%');
  confere(await ev(`document.documentElement.classList.contains('ov-transp') && getComputedStyle(document.body).backgroundColor === 'rgba(0, 0, 0, 0)'`), 'página transparente no overlay');
  confere(Math.abs((await alfa('#ov')) - 0.4) < 0.01, `fundo do overlay a 40% (${await alfa('#ov')})`);
  const corTexto = await ev(`getComputedStyle(document.querySelector('#ov-corpo h3')).color`);
  confere(!/rgba/.test(corTexto) && (await ev(`getComputedStyle(document.querySelector('#ov-corpo')).opacity`)) === '1', `texto 100% visível (${corTexto})`);
  confere(await ev(`document.body.classList.contains('ov-contorno') && getComputedStyle(document.querySelector('#ov')).textShadow !== 'none'`), 'abaixo de 60%: contorno escuro no texto');
  confere(await ev(`getComputedStyle(document.querySelector('#ov-corpo .ic')).filter.includes('drop-shadow')`), 'abaixo de 60%: sombra nos ícones');
  confere((await ev(`document.querySelector('#ov-op').value`)) === '40', 'controle Fundo na barra do overlay = 40');
  // mouse em cima: fundo a 90%
  await mouse(150, 200);
  confere(Math.abs((await alfa('#ov')) - 0.9) < 0.01, `mouse em cima: fundo a 90% (${await alfa('#ov')})`);
  await mouse(1500, 900);
  await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x: -5, y: -5 });
  await ev(`document.querySelector('#ov').dispatchEvent(new MouseEvent('mouseleave'))`);
  // prints com o mouse fora: fundo 0, 40 e 100
  await ev(`document.body.classList.remove('ov-mouse')`); // o cursor do CDP pode ficar "em cima" ao capturar
  for (const v of [0, 40, 100]) {
    await ev(`(() => { const r = document.querySelector('#ov-op'); r.value = ${v}; r.dispatchEvent(new Event('input', { bubbles: true })); r.dispatchEvent(new Event('change', { bubbles: true })); })()`);
    await espera(300);
    confere(Math.abs((await alfa('#ov')) - v / 100) < 0.01, `Fundo ${v}%: alfa ${await alfa('#ov')}`);
    await print(`overlay-fundo-${v}.png`, true);
  }
  await ev(`window.__POE2_TESTE__.render(); document.body.classList.toggle('ov-mouse', S.est.config.ov_fundo_mouse !== false)`);
  confere(!(await ev(`document.body.classList.contains('ov-contorno')`)), 'Fundo 100%: sem contorno');
  await espera(300);
  confere(lerCfg().ov_fundo === 100, 'Fundo salvo na configuração (100)');

  // ---- ⚙ → Overlay e ⚙ → Atalhos (janela completa)
  console.log('ajustes');
  await inv('definir_modo', { modo: 'completo' });
  await ate(`!document.body.classList.contains('overlay')`);
  confere(!(await ev(`document.documentElement.classList.contains('ov-transp')`)) && (await ev(`getComputedStyle(document.body).backgroundColor`)) !== 'rgba(0, 0, 0, 0)', 'janela completa: fundo opaco');
  await clicar('#bt-aj');
  await espera(400);
  confere(await ev(`!!document.querySelector('#ov-fundo') && !!document.querySelector('#ov-texto') && !!document.querySelector('#ov-mouse')`), '⚙ → Overlay: Fundo, Texto e ícones, Fundo mais forte ao passar o mouse');
  confere((await ev(`[document.querySelector('#ov-fundo').min, document.querySelector('#ov-fundo').max, document.querySelector('#ov-texto').min, document.querySelector('#ov-texto').max].join()`)) === '0,100,60,100', 'faixas 0–100% e 60–100%');
  await ev(`(() => { const r = document.querySelector('#ov-texto'); r.value = 70; r.dispatchEvent(new Event('input', { bubbles: true })); r.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await espera(300);
  confere((await ev(`getComputedStyle(document.body).getPropertyValue('--tx').trim()`)) === '0.7' && lerCfg().ov_texto === 70, 'Texto e ícones 70%: na hora e salvo');
  await ev(`document.querySelector('#ov-mouse').click()`);
  await espera(300);
  confere(lerCfg().ov_fundo_mouse === false && !(await ev(`document.body.classList.contains('ov-mouse')`)), 'desliga "fundo mais forte ao passar o mouse"');
  await ev(`document.querySelector('#ov-mouse').click()`);

  console.log('atalhos');
  const linhas = await ev(`document.querySelectorAll('#conteudo table.atalhos tr').length - 1`);
  confere(linhas === 12, `12 atalhos na lista (${linhas})`);
  let l = await linhaAtalho(PT['at.modo']);
  confere(l.includes('Ctrl+Shift+O') && l.includes(PT['at.onde.global']), `alternar overlay/janela completa: ${l.replace(/\s+/g, ' ')}`);
  confere((await linhaAtalho(PT['at.busca'])).includes(PT['at.onde.app']), 'busca: "no app"');
  confere((await linhaAtalho('Ctrl+C')).includes(PT['at.onde.jogo']), 'Ctrl+C: "no jogo"');
  await ev(`document.getElementById('atalhos').scrollIntoView()`);
  await print('ajustes-atalhos.png');

  // gravar atalho_modo: Ctrl+Shift+B (do Mostrar) é recusado; Ctrl+Alt+J vale
  await clicar('[data-acao="gravar-atalho"][data-k="atalho_modo"]');
  await espera(300);
  confere((await linhaAtalho(PT['at.modo'])).includes('…'), 'gravando: espera a tecla');
  await tecla('Ctrl+Shift+B');
  l = await linhaAtalho(PT['at.modo']);
  confere(l.includes('Ctrl+Shift+O') && l.includes('Não salvei'), 'conflito com outro atalho: recusado com aviso');
  confere(lerCfg().atalho_modo === 'Ctrl+Shift+O', 'config não mudou');
  await clicar('[data-acao="gravar-atalho"][data-k="atalho_modo"]');
  await tecla('Ctrl+Alt+J');
  l = await linhaAtalho(PT['at.modo']);
  confere(l.includes('Ctrl+Alt+J') && !l.includes('Não salvei'), `novo atalho: ${l.replace(/\s+/g, ' ')}`);
  confere(lerCfg().atalho_modo === 'Ctrl+Alt+J', 'salvo na configuração');
  confere((await ev(`document.querySelector('#bt-overlay').title`)).includes('Ctrl+Alt+J'), 'dica do botão Overlay mostra o atalho novo');
  confere(await ev(`!!document.querySelector('[data-acao="atalho-padrao"][data-k="atalho_modo"]')`), 'botão "Voltar ao padrão"');
  // o Rust também recusa repetição e combinação inválida
  let r = await inv('definir_atalho', { chave: 'atalho_fixar', tecla: 'Ctrl+Alt+J' });
  confere(!r.ok && r.erro === 'repetido:atalho_modo', 'Rust: repetido recusado');
  r = await inv('definir_atalho', { chave: 'atalho_fixar', tecla: 'Ctrl+Nada' });
  confere(!r.ok && r.erro === 'invalido', 'Rust: inválido recusado');
  await clicar('[data-acao="atalho-padrao"][data-k="atalho_modo"]');
  await espera(500);
  confere(lerCfg().atalho_modo === 'Ctrl+Shift+O' && (await linhaAtalho(PT['at.modo'])).includes('Ctrl+Shift+O'), 'voltou ao padrão Ctrl+Shift+O');

  // atalho do app igual a outro atalho do app (tecla do painel Inventário): recusado
  await clicar('[data-acao="gravar-atalho"][data-k="atalho_busca"]');
  await tecla('I');
  l = await linhaAtalho(PT['at.busca']);
  confere(l.includes('Não salvei') && lerCfg().atalho_busca === 'Ctrl+F', 'I já é a tecla do painel Inventário: recusada');
  // global igual a uma tecla do jogo: salva com aviso (e volta ao padrão)
  await clicar('[data-acao="gravar-atalho"][data-k="atalho_fechar"]');
  await tecla('Ctrl+Alt+C');
  l = await linhaAtalho(PT['at.fechar']);
  confere(l.includes(PT['jogo.copiar']) && lerCfg().atalho_fechar === 'Ctrl+Alt+C', 'global = tecla do jogo (Ctrl+Alt+C): salva com aviso de conflito');
  await clicar('[data-acao="atalho-padrao"][data-k="atalho_fechar"]');
  await espera(400);
  confere(lerCfg().atalho_fechar === 'Ctrl+Shift+X', 'Fechar seta de volta ao padrão');
  // no app, Esc não avisa conflito com o jogo (o jogo não recebe a tecla)
  confere(!(await linhaAtalho(PT['at.limpar'])).includes('⚠'), 'Esc (no app) sem aviso de conflito');
  await clicar('[data-acao="gravar-atalho"][data-k="atalho_busca"]');
  await tecla('Ctrl+K');
  await clicar('#bt-aj');
  await espera(200);
  await tecla('Ctrl+K');
  confere(await ev(`document.activeElement?.id === 'busca'`), 'busca no atalho novo (Ctrl+K)');
  await ev(`document.activeElement.blur()`);
  await clicar('[data-acao="atalho-padrao"][data-k="atalho_busca"]');
  await espera(400);
  await tecla('Ctrl+F');
  confere(await ev(`document.activeElement?.id === 'busca'`) && lerCfg().atalho_busca === 'Ctrl+F', 'de volta ao Ctrl+F');
  await ev(`document.activeElement.blur()`);
  // Esc cancela a gravação sem mudar nada
  await clicar('[data-acao="gravar-atalho"][data-k="atalho_fechar"]');
  await tecla('Escape');
  confere(lerCfg().atalho_fechar === 'Ctrl+Shift+X' && !(await ev(`S.gravAt`)), 'Esc cancela a gravação');

  // ---- botão ? (resumo)
  console.log('resumo dos atalhos');
  await clicar('#abas [data-aba="agora"]'); // sem caminhos de pasta atrás do resumo
  await espera(300);
  await clicar('#bt-ajuda');
  await espera(300);
  confere(await ev(`!document.querySelector('#ajuda').hidden && document.querySelectorAll('#ajuda table.atalhos tr').length === 13`), '? no topo abre o resumo');
  await print('atalhos-resumo.png');
  await tecla('Escape');
  confere(await ev(`document.querySelector('#ajuda').hidden`), 'Esc fecha o resumo');
  // inglês
  await clicar('#bt-aj');
  await espera(300);
  await ev(`document.querySelector('[data-idioma="en"]').click()`);
  await espera(600);
  await clicar('#bt-ajuda');
  await espera(300);
  const ajEn = await ev(`document.querySelector('#ajuda').innerText`);
  confere(ajEn.includes(EN['at.modo']) && ajEn.includes(EN['at.onde.global']), 'resumo em inglês');
  await clicar('[data-acao="ajuda-fechar"]');
  await ev(`document.querySelector('[data-idioma="misto"]').click()`);
  await espera(500);
  // no overlay
  await inv('definir_modo', { modo: 'overlay' });
  await ate(`document.body.classList.contains('overlay')`);
  await clicar('#ov-ajuda');
  await espera(300);
  confere(await ev(`!document.querySelector('#ajuda').hidden && document.querySelector('#ajuda').innerText.includes('Ctrl+Shift+O')`), '? no overlay abre o resumo');
  await print('overlay-atalhos.png', true);
  await clicar('[data-acao="ajuda-fechar"]');
} catch (e) {
  falhas++;
  console.log('ERRO: ' + e.message);
} finally {
  try { ws?.close(); } catch (_) { /* */ }
  proc.kill();
}
console.log(`\n${oks} ok, ${falhas} falha(s)`);
process.exit(falhas ? 1 : 0);
