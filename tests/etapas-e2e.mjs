// Teste de ponta a ponta das etapas do guia e do leitor de .build (1.7.0), no app de verdade (WebView2 via CDP).
//
// uso: node tests/etapas-e2e.mjs <poe2-build.exe> <pasta-de-dados-de-teste> <pasta-webview2-de-teste> <pasta-com-.build> [pasta-dos-prints]
//
// Nunca usa a pasta de dados de quem usa o app (POE2BUILD_DADOS e WEBVIEW2_USER_DATA_FOLDER vêm dos
// argumentos). O Client.txt é um arquivo falso dentro da pasta de teste: o teste escreve nele as
// linhas de área e de nível, como o jogo faria. Não envia tecla nem clique ao sistema.
//
// <pasta-com-.build>: os 4 arquivos do Cold Spark e o do Screamheart (qualquer .build serve).
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, dados, wv2, pastaBuild, prints] = process.argv.slice(2);
if (!exe || !dados || !wv2 || !pastaBuild) {
  console.error('uso: node tests/etapas-e2e.mjs <exe> <pasta-dados> <pasta-wv2> <pasta-com-.build> [pasta-prints]');
  process.exit(2);
}
const raiz = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, '$1')), '..');
const PT = JSON.parse(fs.readFileSync(path.join(raiz, 'ui/i18n/pt-BR.json'), 'utf8'));
const PORTA = 9341;
const espera = (ms) => new Promise((r) => setTimeout(r, ms));

// ---- pasta de teste limpa (só a pasta passada no argumento)
fs.rmSync(path.join(dados, 'builds'), { recursive: true, force: true });
for (const f of ['config.json', 'progresso.json', 'equipados.json', 'aprendidos.json']) fs.rmSync(path.join(dados, f), { force: true });
fs.mkdirSync(dados, { recursive: true });
const log = path.join(dados, 'Client.txt');
const hora = () => '2026/12/13 10:00:00 1 abc';
const area = (cod, nome) => `${hora()} [DEBUG Client 1] Generating level 10 area "${cod}" with seed 1\n${hora()} [INFO Client 1] : You have entered ${nome}.\n`;
const nivel = (n) => `${hora()} [INFO Client 1] : Teste (Shadow) is now level ${n}\n`;
fs.writeFileSync(log, nivel(10) + area('G1_2', 'Clearfell'));
fs.writeFileSync(path.join(dados, 'config.json'), JSON.stringify({ idioma: 'misto', aba: 'agora', modo: 'completo', build: 'shadow-adagas', client_txt: log, paineis: { ligado: false } }, null, 2));
const escrever = (txt) => fs.appendFileSync(log, txt);

// .build do Cold Spark e do Screamheart
const arqs = fs.readdirSync(pastaBuild, { recursive: true }).filter((f) => String(f).endsWith('.build')).map((f) => path.join(pastaBuild, String(f)));
const cold = arqs.filter((f) => /Cold Spark/i.test(f));
const scream = arqs.find((f) => /Screamheart/i.test(f));
// .build "Acts 4-5+" do mesmo guia: feito a partir do Screamheart com o nome da etapa e Gold Amulet no nível 35
const falso = path.join(dados, 'acts-4-5.build');
if (scream) {
  const b = JSON.parse(fs.readFileSync(scream, 'utf8').replace(/^﻿/, ''));
  b.name = "🔰 Leveling: Acts 4-5+ - Screamheart's";
  const am = b.inventory_slots.find((s) => s.inventory_id === 'Amulet1');
  am.additional_text = 'Gold Amulet\n1. +30 to Spirit\n2. +2 to Level of all Projectile Skills';
  am.level_interval = [35, 100];
  fs.writeFileSync(falso, JSON.stringify(b));
}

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
const etapa = async (id) => { await ev(`document.querySelector('[data-acao="etapa"][data-v="${id}"]').click()`); await espera(300); };
const inv = (cmd, args = {}) => ev(`window.__TAURI__.core.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
async function print(nome) {
  if (!prints) return;
  fs.mkdirSync(prints, { recursive: true });
  const r = await cdp('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(prints, nome), Buffer.from(r.data, 'base64'));
  console.log('  print ' + path.join(prints, nome));
}
const AMULETO = 'Item Class: Amulets\nRarity: Rare\nStorm Charm\nGold Amulet\n--------\nRequires: Level 30\n--------\nItem Level: 40\n--------\n+30 to Spirit\n+2 to Level of all Projectile Skills\n+20 to maximum Life\n';
const naoInf = PT.nao_informado;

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
  if (!(await ate(`document.querySelector('#conteudo')?.innerText.length > 200`, 15000))) throw new Error('a interface não carregou');
  // gancho de teste da página: S, carregar(id), render()
  await ev(`document.dispatchEvent(new Event('poe2-teste')); window.S = window.__POE2_TESTE__.S; true`);
  await ate(`S.area?.ato === 1`, 8000);

  // ---- Gemas: etapa pelo ato do Client.txt
  console.log('gemas por etapa');
  await abrir('gemas');
  let tabs = await ev(`[...document.querySelectorAll('#conteudo .etapas button')].map((b) => b.innerText + (b.classList.contains('atual') ? '*' : ''))`);
  confere(tabs.length === 4 && tabs[0].endsWith('*'), `4 etapas, atual = Atos 1-2: ${tabs.join(' | ')}`);
  let cartoes = await ev(`document.querySelectorAll('#conteudo .cartao').length`);
  confere(cartoes === 7, `Atos 1-2: 7 cartões (${cartoes})`);
  confere(!(await texto()).includes('Herald of Ash'), 'sem Herald of Ash nos Atos 1-2');
  await etapa('atos-3-4');
  let g = await texto();
  confere(g.includes('Herald of Ash') && (await ev(`[...document.querySelectorAll('#conteudo .cartao.novo')].some((c) => c.innerText.includes('Herald of Ash'))`)), 'Herald of Ash nos Atos 3-4, marcado como novo');
  confere(g.includes('Magnified Area II') && g.includes('Elemental Focus'), 'suportes do Herald of Ash');
  confere(g.includes('O que mudou desde') && /entra\s+Herald of Ash/.test(g), 'o que mudou: entra Herald of Ash');
  confere(/Brutality I\s*→\s*Brutality II|Ricochet I\s*→\s*Ricochet II/.test(g), 'o que mudou: troca de nível do suporte (I → II)');
  confere(g.includes('Set 1') && g.includes('Set 2'), 'set de armas nos cartões');
  confere(!g.includes(naoInf), `sem "${naoInf}" na aba Gemas`);
  await print('gemas-etapas.png');

  // ---- troca de ato: aviso de etapa + pesos da seta
  console.log('troca de ato');
  escrever(area('G3_1', 'Ziggurat Encampment'));
  confere(await ate(`S.area?.ato === 3`), 'área do Ato 3 lida do Client.txt');
  confere(await ate(`!!S.avisoEtapa`), 'aviso de etapa nova');
  let it = await inv('itens_estado');
  confere(it.pesos?.etapa === 'atos-3-4', `pesos da seta na etapa ${it.pesos?.etapa}`);
  confere(!it.pesos.stats.espirito, 'Atos 3-4: Espírito ainda não conta');
  escrever(area('G4_town', 'Kingsmarch'));
  confere(await ate(`S.area?.ato === 4`), 'área do Ato 4 lida do Client.txt');
  await espera(500);
  it = await inv('itens_estado');
  confere(it.pesos?.etapa === 'atos-4-5', `pesos da seta na etapa ${it.pesos?.etapa}`);
  confere(JSON.stringify(it.pesos.stats.espirito?.espacos) === '["amuleto"]', 'Atos 4-5+: Espírito conta no amuleto');
  confere(JSON.stringify(it.pesos.stats.nivel_proj?.espacos) === '["amuleto"]', 'Atos 4-5+: +nível de projétil conta no amuleto');
  const r = await inv('avaliar_item', { texto: AMULETO });
  const lin = (r.ultimo?.resultado?.linhas || []).join(' | ');
  confere(/espírito/i.test(lin) && /projétil/i.test(lin), `seta do amuleto cita espírito e projétil: ${lin}`);
  await abrir('agora');
  confere((await texto()).includes('Nova etapa do guia: Nivelamento: Atos 4-5+'), 'aviso na tela Agora');
  await ev(`window.__TAURI__.core.invoke('definir_modo', { modo: 'overlay' })`);
  await ate(`!document.querySelector('#ov').hidden`);
  await espera(700);
  confere((await texto('#ov')).includes('Nova etapa do guia'), 'aviso de etapa no overlay');
  await print('overlay-etapa.png');
  await ev(`window.__TAURI__.core.invoke('definir_modo', { modo: 'completo' })`);
  await espera(800);

  // ---- Equipamento: boneco com os itens sugeridos
  console.log('equipamento');
  await abrir('equip');
  const slots = await ev(`[...document.querySelectorAll('.boneco.sugerido .slot')].map((s) => s.innerText.split('\\n')[0] + '|' + s.innerText.split('\\n')[1])`);
  confere(slots.length === 10, `10 espaços no boneco sugerido (${slots.length})`);
  const am = await ev(`(() => { const s = [...document.querySelectorAll('.boneco.sugerido .slot')].find((x) => x.getAttribute('aria-label') === 'Amuleto'); s.focus(); return s.innerText; })()`);
  confere(am.includes('Gold Amulet') && am.includes('Prioridade 9'), 'amuleto: Gold Amulet, prioridade 9');
  confere(am.includes('+30 de espírito') && am.includes('+2 ao nível de todas as habilidades de projétil'), 'afixos do amuleto em português');
  confere((await texto()).includes('Nesta etapa a seta de itens também conta'), 'pesos da etapa listados');
  await print('equip-sugerido.png');

  // ---- Árvore e ascendência
  console.log('árvore');
  await abrir('arvore');
  const nots = await ev(`document.querySelectorAll('ol.nots li').length`);
  const novos = await ev(`document.querySelectorAll('ol.nots li.novo').length`);
  confere(nots === 27 && novos === 4, `Atos 4-5+: 27 notáveis, 4 novos (${nots}, ${novos})`);
  confere(!(await texto()).includes(naoInf), `sem "${naoInf}" na árvore`);
  await print('arvore-etapas.png');
  await abrir('asc');
  const asc = await texto();
  const ia = asc.indexOf("Maligaro's Workshop", asc.indexOf('Ordem no planner')), ib = asc.indexOf('The Grand Heist', ia), ic = asc.indexOf("Cadigan's Forge", ib);
  confere(ia > 0 && ib > ia && ic > ib, 'ascendência na ordem do arquivo');

  // ---- leitor de .build: junta com o guia (mesmo nome de etapa) e aviso por nível
  console.log('importar .build');
  if (scream) {
    const m = await inv('importar_arquivos', { caminhos: [falso] });
    confere((m.mescladas || []).includes('shadow-adagas'), 'Acts 4-5+ juntado com o guia');
    confere(fs.existsSync(path.join(dados, 'builds', 'shadow-adagas.json')), 'build juntada salva na pasta de teste');
    await ev(`window.__POE2_TESTE__.carregar('shadow-adagas')`);
    await espera(800);
    escrever(nivel(34));
    await espera(1200);
    escrever(nivel(35));
    confere(await ate(`S.avisosNivel.some((a) => (a.entra || []).includes('Gold Amulet'))`), 'Nível 35: entra Gold Amulet');
    await abrir('agora');
    const ag = await texto();
    const av = await ev(`[...document.querySelectorAll('#conteudo .aviso-nivel')].map((x) => x.innerText.replace(/\\s+/g, ' ')).join(' / ')`);
    confere(/nível 35: entra Gold Amulet/i.test(av), `aviso na tela Agora: "${av}"`);
    confere(!ag.includes('Nova etapa do guia'), 'aviso por nível tem prioridade sobre o de etapa');
    await print('aviso-nivel.png');
    const n = await inv('importar_arquivos', { caminhos: [scream] });
    confere(n.builds?.length === 1 && !(n.mescladas || []).length, `Screamheart Acts 1-4: build nova (${n.builds?.[0]?.nome})`);
  }
  confere(cold.length === 4, `4 arquivos do Cold Spark (${cold.length})`);
  const c = await inv('importar_arquivos', { caminhos: cold });
  const cb = c.builds?.[0];
  confere(cb?.etapas === 4 && !(c.mescladas || []).length, `Cold Spark: 1 build, 4 etapas (${cb?.nome})`);
  const salvo = JSON.parse(fs.readFileSync(path.join(dados, 'builds', cb.id + '.json'), 'utf8'));
  const gem = salvo.etapas.flatMap((e) => e.gemas.flatMap((x) => [x.nome, ...x.suportes]));
  confere(gem.includes('Spark') && gem.includes('Orb of Storms') && gem.includes('Comet'), 'ids de gema viraram nomes (Spark, Orb of Storms, Comet)');
  const crus = gem.filter((x) => /^(SkillGem|SupportGem)/.test(x));
  confere(crus.every((x) => salvo.faltando.some((f) => f.pt.includes(x))), `ids sem nome listados em "faltando": ${crus.join(', ') || 'nenhum'}`);
  confere(salvo.faltando.some((f) => /Passivas sem nome/.test(f.pt)), 'passivas pequenas listadas em "faltando"');
  confere(JSON.stringify(salvo.etapas.map((e) => e.niveis)) === '[[1,15],[16,30],[31,55],[56,95]]', 'faixas de nível das etapas');
  const anel = salvo.etapas[3].equipamento.leftRing;
  confere(anel.nome === 'Prismatic Ring' && anel.mods.length === 6 && anel.nivel === 35, 'anel: nome, 6 afixos e nível 35');
  confere(salvo.etapas[3].equipamento.gloves.nome === null && salvo.etapas[3].equipamento.gloves.notas.length > 3, 'luvas sem item: só as notas');
  await ev(`window.__POE2_TESTE__.carregar(${JSON.stringify(cb.id)})`);
  await espera(1000);
  escrever(nivel(21));
  await espera(1200);
  escrever(nivel(22));
  confere(await ate(`S.avisosNivel.some((a) => (a.entra || []).includes('Elemental Weakness'))`), 'Cold Spark nível 22: entra Elemental Weakness');
  await abrir('gemas');
  tabs = await ev(`[...document.querySelectorAll('#conteudo .etapas button')].map((b) => b.innerText + (b.classList.contains('atual') ? '*' : ''))`);
  confere(tabs.length === 4 && tabs[1].endsWith('*'), `Cold Spark: etapa atual pelo nível 22 = ${tabs[1]}`);
  g = await texto();
  confere(g.includes('Spark') && !g.includes('SkillGemSpark'), 'Cold Spark: nomes das gemas');
  await print('coldspark-gemas.png');
  await abrir('equip');
  confere((await ev(`document.querySelectorAll('.boneco.sugerido .slot').length`)) === 10, 'Cold Spark: boneco sugerido');
  await abrir('agora');
  confere((await texto()).length > 100, 'Cold Spark: tela Agora abre');
  await abrir('ajustes');
  await ev(`S.importacao = ${JSON.stringify(c)}; window.__POE2_TESTE__.render(); document.querySelectorAll('code').forEach((c) => { if (/Users/i.test(c.textContent)) c.textContent = '%APPDATA%\\\\com.poe2build.app\\\\builds'; }); document.getElementById('importacao')?.scrollIntoView({ block: 'center' })`);
  await espera(300);
  confere((await texto()).includes('Importar .build'), 'botão Importar .build em ⚙ → Builds');
  await print('importar-build.png');
} catch (e) {
  falhas++;
  console.log('ERRO: ' + e.message);
} finally {
  try { ws?.close(); } catch (_) { /* */ }
  proc.kill();
}
console.log(`\n${oks} ok, ${falhas} falha(s)`);
process.exit(falhas ? 1 : 0);
