// Teste de ponta a ponta da opção "Fundo transparente" (1.7.2), no app de verdade (WebView2 via CDP).
//
// uso: node tests/transparente-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste>
//
// Abre o app com a opção desligada (modo da 1.7.0), confere o fundo sólido e o controle "Fundo"
// desabilitado, liga a opção, usa "Reiniciar agora" e confere que o app voltou com o fundo transparente e
// as flags da placa de vídeo. Só pastas de teste; cliques são eventos do CDP dentro da página. No fim, fecha
// só os processos deste exe de teste.
import { spawn, execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, dados, wv2] = process.argv.slice(2);
if (!exe || !dados || !wv2) {
  console.error('uso: node tests/transparente-e2e.mjs <exe> <pasta-dados> <pasta-wv2>');
  process.exit(2);
}
const raiz = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, '$1')), '..');
const PT = JSON.parse(fs.readFileSync(path.join(raiz, 'ui/i18n/pt-BR.json'), 'utf8'));
const PORTA = 9345;
const espera = (ms) => new Promise((r) => setTimeout(r, ms));
const exeAbs = path.resolve(exe);

for (const f of ['config.json', 'progresso.json', 'equipados.json', 'aprendidos.json']) fs.rmSync(path.join(dados, f), { force: true });
fs.mkdirSync(dados, { recursive: true });
const cfgArq = path.join(dados, 'config.json');
fs.writeFileSync(cfgArq, JSON.stringify({ idioma: 'misto', aba: 'ajustes', modo: 'completo', build: 'shadow-adagas', ov_transparente: false, ov_fundo: 40, paineis: { ligado: false } }, null, 2));
const lerCfg = () => JSON.parse(fs.readFileSync(cfgArq, 'utf8'));

// linhas de comando dos processos do WebView2 desta pasta de teste
function linhasWebview() {
  const ps = `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*${path.basename(wv2)}*' } | ForEach-Object { $_.CommandLine }`;
  return execFileSync('powershell', ['-NoProfile', '-Command', ps], { encoding: 'utf8' });
}
function fecharTeste() {
  const ps = `Get-CimInstance Win32_Process -Filter "Name='poe2-build.exe'" | Where-Object { $_.ExecutablePath -eq '${exeAbs.replace(/'/g, "''")}' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }`;
  try { execFileSync('powershell', ['-NoProfile', '-Command', ps]); } catch (_) { /* já fechou */ }
}

const env = { ...process.env, POE2BUILD_DADOS: dados, WEBVIEW2_USER_DATA_FOLDER: wv2, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORTA}` };
spawn(exe, [], { env, stdio: 'ignore', detached: false });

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
async function conectar() {
  let alvo;
  for (let i = 0; i < 200 && !alvo; i++) {
    await espera(250);
    try { alvo = (await (await fetch(`http://127.0.0.1:${PORTA}/json/list`)).json()).find((x) => x.type === 'page'); } catch (_) { /* abrindo */ }
  }
  if (!alvo) throw new Error('WebView2 não abriu a porta de depuração');
  ws = new WebSocket(alvo.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); const p = pend.get(d.id); if (p) { pend.delete(d.id); d.error ? p.rej(new Error(d.error.message)) : p.res(d.result); } };
  if (!(await ate(`document.querySelector('#conteudo')?.innerText.length > 100`, 15000))) throw new Error('a interface não carregou');
  await ev(`document.dispatchEvent(new Event('poe2-teste')); window.S = window.__POE2_TESTE__.S; true`);
}
const inv = (cmd, args = {}) => ev(`window.__TAURI__.core.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);

try {
  await conectar();
  console.log('opção desligada (modo da 1.7.0)');
  confere((await ev(`S.est.transparente_ativo`)) === false, 'app abriu sem fundo transparente');
  let lin = linhasWebview();
  confere(lin.includes('--disable-gpu-compositing') && !lin.includes('--in-process-gpu'), 'WebView2 sem a placa de vídeo (flags da 1.7.0)');
  confere(await ev(`!document.querySelector('#ov-transp').checked`), 'caixa "Fundo transparente" desmarcada');
  confere(await ev(`document.querySelector('#ov-fundo').disabled && document.querySelector('#conteudo').innerText.includes(${JSON.stringify(PT['aj.fundo.desligado'].slice(0, 20))})`), '"Fundo" desabilitado, com explicação');
  confere(await ev(`!document.querySelector('#aviso-reiniciar')`), 'sem aviso de reiniciar');
  await inv('definir_modo', { modo: 'overlay' });
  await ate(`document.body.classList.contains('overlay')`);
  await espera(400);
  confere(await ev(`!document.documentElement.classList.contains('ov-transp') && getComputedStyle(document.querySelector('#ov')).backgroundColor === 'rgb(10, 9, 11)'`), 'overlay com fundo sólido (mesmo com Fundo 40% salvo)');
  confere(await ev(`document.querySelector('#ov-op').disabled && !document.body.classList.contains('ov-contorno')`), 'controle da barra desabilitado e sem contorno');
  await inv('definir_modo', { modo: 'completo' });
  await ate(`!document.body.classList.contains('overlay')`);
  await ev(`document.querySelector('#bt-aj').click()`);
  await espera(400);

  console.log('liga e reinicia');
  await ev(`document.querySelector('#ov-transp').click()`);
  await espera(400);
  confere(lerCfg().ov_transparente === true, 'opção salva na configuração');
  confere(await ev(`!!document.querySelector('#aviso-reiniciar [data-acao="reiniciar"]') && document.querySelector('#aviso-reiniciar').innerText.includes(${JSON.stringify(PT['aj.reinicie'])})`), '"Reinicie o app para aplicar" com "Reiniciar agora"');
  confere(await ev(`document.querySelector('#ov-fundo').disabled`), 'até reiniciar, "Fundo" continua desabilitado');
  ws.onclose = null;
  ev(`document.querySelector('[data-acao="reiniciar"]').click()`).catch(() => {});
  await espera(2500);
  try { ws.close(); } catch (_) { /* */ }
  await conectar();
  confere((await ev(`S.est.transparente_ativo`)) === true, 'depois de reiniciar: fundo transparente valendo');
  lin = linhasWebview();
  confere(lin.includes('--in-process-gpu') && !lin.includes('--disable-gpu-compositing'), 'WebView2 com composição na placa de vídeo');
  confere(await ev(`!document.querySelector('#ov-fundo').disabled && !document.querySelector('#aviso-reiniciar') && document.querySelector('#ov-transp').checked`), '"Fundo" habilitado, aviso sumiu');
  await inv('definir_modo', { modo: 'overlay' });
  await ate(`document.body.classList.contains('overlay')`);
  await espera(400);
  const a = await ev(`getComputedStyle(document.querySelector('#ov')).backgroundColor`);
  confere(a === 'rgba(10, 9, 11, 0.4)' && (await ev(`document.documentElement.classList.contains('ov-transp')`)), `overlay com Fundo 40% (${a})`);
} catch (e) {
  falhas++;
  console.log('ERRO: ' + e.message);
} finally {
  try { ws?.close(); } catch (_) { /* */ }
  fecharTeste();
}
console.log(`\n${oks} ok, ${falhas} falha(s)`);
process.exit(falhas ? 1 : 0);
