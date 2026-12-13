// Teste de ponta a ponta do idioma do app (1.6.0), no app de verdade (WebView2 via CDP).
//
// uso: node tests/idioma-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste> [pasta-dos-prints]
//
// Nunca usa a pasta de dados de quem usa o app: os dados e o perfil do WebView2 vêm dos
// argumentos (POE2BUILD_DADOS e WEBVIEW2_USER_DATA_FOLDER). Não envia tecla nem clique ao
// sistema: tudo é feito dentro da página (DOM) e pelos comandos do próprio app.
//
// Confere, para os 4 modos (pt, en, misto, misto_trad):
//  - textos da interface e nomes do jogo (ato 1: "Ogham Farmlands" / "Glebas de Ogham");
//  - troca sem reiniciar, inclusive com o overlay aberto;
//  - busca pelos dois idiomas em qualquer modo;
//  - seta de itens (último item avaliado) no idioma do app.
// Salva um print da tela Agora de cada modo em [pasta-dos-prints].
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, dados, wv2, prints] = process.argv.slice(2);
if (!exe || !dados || !wv2) {
  console.error('uso: node tests/idioma-e2e.mjs <exe> <pasta-dados> <pasta-wv2> [pasta-prints]');
  process.exit(2);
}
const raiz = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, '$1')), '..');
const PT = JSON.parse(fs.readFileSync(path.join(raiz, 'ui/i18n/pt-BR.json'), 'utf8'));
const EN = JSON.parse(fs.readFileSync(path.join(raiz, 'ui/i18n/en.json'), 'utf8'));
const PORTA = 9339;
const espera = (ms) => new Promise((r) => setTimeout(r, ms));

// ---- config de teste
const arqCfg = path.join(dados, 'config.json');
const cfg = fs.existsSync(arqCfg) ? JSON.parse(fs.readFileSync(arqCfg, 'utf8')) : {};
Object.assign(cfg, { idioma: 'misto', aba: 'agora', modo: 'completo', build: 'shadow-adagas' });
cfg.paineis = { ...(cfg.paineis || {}), ligado: false };
fs.mkdirSync(dados, { recursive: true });
fs.writeFileSync(arqCfg, JSON.stringify(cfg, null, 2));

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
const texto = (sel = '#conteudo') => ev(`document.querySelector(${JSON.stringify(sel)})?.innerText || ''`);
async function ate(cond, ms = 8000) {
  const fim = Date.now() + ms;
  while (Date.now() < fim) { if (await ev(cond).catch(() => false)) return true; await espera(150); }
  return false;
}
const abrir = async (aba) => { await ev(`document.querySelector('#abas [data-aba="${aba}"], [data-aba="${aba}"]').click()`); await espera(400); };
// mesma ação do rádio em ⚙ → Idioma (evento change), sem clique de mouse
async function trocar(m) {
  await ev(`(() => { const i = document.createElement('input'); i.type = 'radio'; i.dataset.idioma = '${m}'; i.hidden = true; document.body.append(i); i.dispatchEvent(new Event('change', { bubbles: true })); i.remove(); })()`);
  await espera(1200);
}
async function print(nome) {
  if (!prints) return;
  fs.mkdirSync(prints, { recursive: true });
  const r = await cdp('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(prints, nome), Buffer.from(r.data, 'base64'));
  console.log('  print ' + path.join(prints, nome));
}

const BOTAS = 'Item Class: Boots\nRarity: Rare\nDusk Track\nLaced Boots\n--------\nEvasion Rating: 96 (augmented)\n--------\nRequires: Level 22, 33 Dex\n--------\nItem Level: 25\n--------\n25% increased Movement Speed\n+31 to maximum Life\n+24% to Fire Resistance\n+9% to Chaos Resistance\n';

// o que cada modo deve mostrar: [interface, nome do jogo]
const MODOS = {
  pt: { ui: PT, area: 'Glebas de Ogham', naoArea: 'Ogham Farmlands' },
  en: { ui: EN, area: 'Ogham Farmlands', naoArea: 'Glebas de Ogham' },
  misto: { ui: PT, area: 'Ogham Farmlands', naoArea: 'Glebas de Ogham' },
  misto_trad: { ui: PT, area: 'Glebas de Ogham (Ogham Farmlands)', naoArea: null },
};
// texto do guia (1.6.1): inglês só no modo English
const GUIA = { pt: 'Entregue os mantimentos (40/40)', en: 'Hand in the supplies (40/40)' };
// concordância (1.6.1): o nome vem depois de "o chefe", nunca de "o" sozinho
const CHEFE = { pt: 'mate o chefe Rei nas Brumas', en: 'kill the boss King in the Mists', misto: 'mate o chefe King in the Mists', misto_trad: 'mate o chefe Rei nas Brumas (King in the Mists)' };

try {
  // ---- conecta no WebView2
  let alvo;
  for (let i = 0; i < 160 && !alvo; i++) {
    await espera(250);
    try { alvo = (await (await fetch(`http://127.0.0.1:${PORTA}/json/list`)).json()).find((x) => x.type === 'page'); } catch (_) { /* ainda abrindo */ }
  }
  if (!alvo) throw new Error('WebView2 não abriu a porta de depuração');
  ws = new WebSocket(alvo.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); const p = pend.get(d.id); if (p) { pend.delete(d.id); d.error ? p.rej(new Error(d.error.message)) : p.res(d.result); } };
  if (!(await ate(`document.querySelector('#conteudo')?.innerText.length > 200`, 15000))) {
    throw new Error('a interface não carregou: ' + (await ev(`location.href + ' | ' + document.body.innerText.slice(0, 300)`).catch((e) => e.message)));
  }

  // liga o gancho de teste da página (fmt/nj)
  await ev(`document.dispatchEvent(new Event('poe2-teste'))`);

  // ---- seta: avalia um item antes de trocar o idioma
  await ev(`window.__TAURI__.core.invoke('avaliar_item', { texto: ${JSON.stringify(BOTAS)} })`);

  for (const m of ['misto', 'pt', 'en', 'misto_trad']) {
    console.log(`modo ${m}`);
    const x = MODOS[m];
    await trocar(m);
    await abrir('agora');
    const ag = await ev(`document.body.innerText`);
    confere(ag.includes(x.ui['aba.agora']) && ag.includes(x.ui['agora.gemas'] ?? ''), `interface: "${x.ui['aba.agora']}"`);
    confere((await ev(`document.documentElement.lang`)) === (m === 'en' ? 'en' : 'pt-BR'), 'lang do documento');
    confere((await ev(`document.querySelector('#busca').placeholder`)) === x.ui['busca.ph'], 'placeholder da busca');
    await print(`agora-${m}.png`);

    await abrir('ato1');
    const a1 = await texto();
    confere(a1.includes(x.area), `nome do jogo no ato 1: "${x.area}"`);
    if (x.naoArea) confere(!a1.includes(x.naoArea), `sem "${x.naoArea}"`);
    // texto do guia no idioma
    const g = m === 'en' ? GUIA.en : GUIA.pt, ng = m === 'en' ? GUIA.pt : GUIA.en;
    confere(a1.includes(g) && !a1.includes(ng), `texto do guia: "${g}"`);
    confere(a1.includes(CHEFE[m]), `concordância: "${CHEFE[m]}"`);
    // plural: sem plural oficial fica o singular; com pt_plural/en_plural usa o plural
    const pl = await ev(`(() => { const H = window.__POE2_TESTE__, n = H.S.b.nomes['Small Soul Core'];
      const sem = H.fmt('{{Small Soul Core|plural}}');
      n.pt_plural = 'PLURAL-PT'; n.en_plural = 'PLURAL-EN';
      const com = H.fmt('{{Small Soul Core|plural}}'), um = H.fmt('{{Small Soul Core}}');
      delete n.pt_plural; delete n.en_plural;
      return { sem, com, um, x2: H.fmt('{{Medium Soul Core}} x2') }; })()`);
    const esperado = { pt: ["Núcleo d'Alma Pequeno", 'PLURAL-PT'], en: ['Small Soul Core', 'PLURAL-EN'], misto: ['Small Soul Core', 'PLURAL-EN'], misto_trad: ["Núcleo d'Alma Pequeno (Small Soul Core)", 'PLURAL-PT (PLURAL-EN)'] }[m];
    const des = (h) => h.replace(/&#39;/g, "'");
    confere(des(pl.sem) === esperado[0] && des(pl.um) === esperado[0], `plural sem nome oficial = singular: "${des(pl.sem)}"`);
    confere(pl.com === esperado[1], `plural com nome oficial: "${pl.com}"`);
    confere(/x2$/.test(pl.x2), `quantidade: "${des(pl.x2)}"`);
    // gemas: no misto com tradução, o inglês vai numa segunda linha
    await abrir('gemas');
    const seg = await ev(`document.querySelectorAll('#conteudo .nm-en').length`);
    confere(m === 'misto_trad' ? seg > 5 : seg === 0, `segunda linha nas gemas: ${seg}`);
    if (m === 'misto_trad') await print('gemas-misto_trad.png');

    // busca nos dois idiomas
    for (const q of ['Glebas de Ogham', 'Ogham Farmlands', 'Golpe da Víbora', 'Viper Strike', 'mantimentos', 'supplies']) {
      await ev(`(() => { const b = document.querySelector('#busca'); b.value = ${JSON.stringify(q)}; b.dispatchEvent(new Event('input', { bubbles: true })); })()`);
      await espera(500);
      const n = await ev(`document.querySelectorAll('#conteudo .res').length`);
      confere(n > 0, `busca "${q}": ${n} resultado(s)`);
    }
    await ev(`(() => { const b = document.querySelector('#busca'); b.value = ''; b.dispatchEvent(new Event('input', { bubbles: true })); })()`);

    // seta de itens (texto vem do Rust)
    const it = await ev(`window.__TAURI__.core.invoke('itens_estado')`);
    const tit = it?.ultimo?.resultado?.titulo || '';
    confere(m === 'en' ? tit.includes('Boots') : tit.includes('Botas'), `seta: "${tit}"`);
    const esp = (it?.espacos || []).find((e) => e.id === 'botas')?.nome;
    confere(esp === (m === 'en' ? 'Boots' : 'Botas'), `nome do espaço: "${esp}"`);
  }

  // ---- overlay: troca com o overlay aberto
  console.log('overlay');
  await trocar('misto');
  await ev(`window.__TAURI__.core.invoke('definir_modo', { modo: 'overlay' })`);
  await ate(`!document.querySelector('#ov').hidden`);
  await espera(800);
  let ov = await texto('#ov');
  confere(ov.includes(PT['ov.agora'] || PT['aba.agora']), `overlay em português: "${PT['ov.agora']}"`);
  await trocar('en');
  ov = await texto('#ov');
  confere(ov.includes(EN['ov.agora'] || EN['aba.agora']) && !ov.includes(PT['ov.agora']), `overlay em inglês na hora: "${EN['ov.agora']}"`);
  await print('overlay-en.png');
  await trocar('misto');
  await ev(`window.__TAURI__.core.invoke('definir_modo', { modo: 'completo' })`);
  await espera(800);
} catch (e) {
  falhas++;
  console.log('ERRO: ' + e.message);
} finally {
  try { ws?.close(); } catch (_) { /* */ }
  proc.kill();
}
console.log(`\n${oks} ok, ${falhas} falha(s)`);
process.exit(falhas ? 1 : 0);
