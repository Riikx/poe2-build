/* PoE2 Build — interface em JS puro. Renderiza só a aba ativa; nada roda em segundo plano. */
(() => {
'use strict';
const T = window.__TAURI__;
const DESK = !!T;
const $ = (s) => document.querySelector(s);

// ---------------------------------------------------------------- API
const api = DESK ? {
  estado: () => T.core.invoke('estado_inicial'),
  build: (id) => T.core.invoke('carregar_build', { id }),
  salvarProgresso: (valor) => T.core.invoke('salvar_progresso', { valor }),
  salvarConfig: (patch) => T.core.invoke('salvar_config', { patch }),
  icone: (f) => T.core.convertFileSrc(f, 'icons'),
} : {
  estado: () => fetch('/api/estado').then((r) => r.json()),
  build: (id) => fetch('/api/build?id=' + encodeURIComponent(id)).then((r) => { if (!r.ok) throw new Error('build'); return r.text(); }),
  salvarProgresso: (valor) => fetch('/api/progresso', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(valor) }),
  salvarConfig: () => Promise.resolve(),
  icone: (f) => '/icons/' + f,
};
const invoke = (cmd, args) => (DESK ? T.core.invoke(cmd, args) : Promise.resolve());

// ---------------------------------------------------------------- estado
const S = {
  est: null, b: null, bid: null, aba: 'agora', area: null, ato: null,
  icones: new Set(), modo: 'completo', indice: [], busca: '', alvo: null, logMsg: null,
  sessao: null, itens: null, avisosNivel: [], ocr: null, codigos: null, exportCod: null, exportMsg: null, ovAba: 'agora', ovAnterior: 'agora', ovAuto: false, inv: null, gplano: null, gravando: null, calib: null,
};
const prog = () => (S.est.progresso[S.bid] ||= { checks: {}, ato: null });
const marcado = (k) => !!prog().checks[k];
let tSalvar = 0;
function salvarProg() {
  clearTimeout(tSalvar);
  tSalvar = setTimeout(() => api.salvarProgresso(S.est.progresso), 300);
}
const cfg = (patch) => { Object.assign(S.est.config, patch); api.salvarConfig(patch); };

// ---------------------------------------------------------------- utilidades
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const slug = (n) => n.toLowerCase().replace(/['’]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'x';
const norm = (a) => String(a || '').normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()
  .replace(/^(the|a|o|as|os)\s+/, '').replace(/[^a-z0-9]+/g, ' ').trim();
const plain = (s) => String(s || '').replace(/\*\*/g, '').replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (m, n, l) => l || n);

function ico(nome, tam = 'm') {
  const f = slug(nome) + '.webp';
  const ini = (nome.replace(/^(the|target:)\s+/i, '').trim()[0] || '?').toUpperCase();
  const tem = S.icones.has(f);
  const img = tem ? `<img src="${api.icone(f)}" loading="lazy" decoding="async" alt="" width="64" height="64">` : '';
  return `<span class="ic ic-${tam}${tem ? '' : ' vazio'}" data-i="${esc(ini)}" title="${esc(nome)}">${img}</span>`;
}
// imagem que falhar vira placeholder com a inicial (sem quebrar o layout)
document.addEventListener('error', (e) => {
  const t = e.target;
  if (t.tagName === 'IMG' && t.parentElement?.classList.contains('ic')) { t.parentElement.classList.add('vazio'); t.remove(); }
}, true);

// **negrito** e [[Nome]] / [[Nome|Rótulo]] = ícone + nome
function fmt(s) {
  const tokens = [];
  let t = String(s ?? '').replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (m, n, l) => {
    tokens.push(`<span class="inl">${ico(n.trim(), 'xs')}<b>${esc(l || n)}</b></span>`);
    return `\u0001${tokens.length - 1}\u0001`;
  });
  t = esc(t).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>');
  return t.replace(/\u0001(\d+)\u0001/g, (m, i) => tokens[+i]);
}

// ---------------------------------------------------------------- áreas e atos
// nomes da área atual: o do log + o nome canônico pelo código (G1_14 -> The Manor Ramparts)
function nomesArea(ev) {
  if (!ev || !ev.area) return [];
  const out = [norm(ev.area)];
  if (ev.canonica) out.push(norm(ev.canonica)); // código aprendido (aprendidos.json)
  const c = ev.codigo;
  if (c && S.b) for (const ato of S.b.atos || []) for (const [k, n] of Object.entries(ato.codigos || {})) {
    if (c === k || c.startsWith(k + '_')) out.push(norm(n));
  }
  return out;
}
function itemNaArea(it, ev) {
  if (!ev || !it || !it.areas) return false;
  const ns = nomesArea(typeof ev === 'string' ? { area: ev } : ev);
  return it.areas.some((x) => ns.includes(norm(x)));
}
function atoDaArea(ev) {
  if (!ev || !S.b) return null;
  const atos = S.b.atos || [];
  const ns = nomesArea(ev);
  if (ev.ato && atos[ev.ato - 1]) return atos[ev.ato - 1].id;
  for (const ato of atos) {
    if ((ato.areas || []).some((x) => ns.includes(norm(x)))) return ato.id;
    for (const sec of ato.secoes || []) if ((sec.itens || []).some((it) => itemNaArea(it, ev))) return ato.id;
  }
  if (ev.ato && atos[ev.ato - 1]) return atos[ev.ato - 1].id;
  return null;
}
const atoPorId = (id) => (S.b.atos || []).find((a) => a.id === id) || (S.b.atos || [])[0];

function pendentes(ato) {
  const out = [];
  for (const sec of ato?.secoes || []) {
    if (sec.tipo !== 'checklist') continue;
    sec.itens.forEach((it) => {
      const k = `${ato.id}/${sec.id}/${it.id}`;
      if (!marcado(k)) out.push({ k, it, sec });
    });
  }
  return out;
}
function contar(ato) {
  let tot = 0, ok = 0;
  for (const sec of ato.secoes || []) if (sec.tipo === 'checklist') sec.itens.forEach((it) => { tot++; if (marcado(`${ato.id}/${sec.id}/${it.id}`)) ok++; });
  return [ok, tot];
}
function proximos() {
  const ato = atoPorId(S.ato);
  const pend = pendentes(ato);
  const aqui = pend.filter((p) => itemNaArea(p.it, S.area));
  const resto = pend.filter((p) => !aqui.includes(p));
  return { ato, aqui, resto, prox: aqui[0] || resto[0] || null };
}

// ---------------------------------------------------------------- render de peças
function ck(k, it, extra = '') {
  const feito = marcado(k);
  const aqui = itemNaArea(it, S.area);
  const au = feito && prog().auto?.[k];
  return `<label class="ck${feito ? ' feito' : ''}${aqui ? ' aqui' : ''}" id="k-${esc(k.replace(/\//g, '-'))}" ${extra}>`
    + `<input type="checkbox" data-k="${esc(k)}"${feito ? ' checked' : ''}><span>${fmt(it.texto)}`
    + (au ? ` <span class="auto" title="Marcado porque ${esc(au.npc)} falou em ${esc(au.area || '?')}">✓ automático`
      + ` <button class="mini" data-acao="desfazer-auto" data-k="${esc(k)}">desfazer</button></span>` : '')
    + '</span></label>';
}
function gemaLinha(g, i) {
  const sups = (g.suportes || []).map((s) => (/^\(/.test(s)
    ? `<span class="sup livre">${esc(s)}</span>`
    : `<span class="sup">${ico(s, 's')}<span>${esc(s)}</span></span>`)).join('');
  return `<div class="card gema" id="k-gema-${i}"><div class="nome">${ico(g.nome, 'g')}<div><strong>${esc(g.nome)}</strong>`
    + `${g.set ? `<span class="badge ouro">${esc(g.set)}</span>` : ''}${g.nota ? `<div class="mut">${fmt(g.nota)}</div>` : ''}</div></div>`
    + `<div class="links">${sups ? '<span class="elo"></span>' + sups : '<span class="mut">suportes não informados no guia</span>'}</div></div>`;
}
// "Gemas atuais": cada linha tem ▸/▾ que abre os detalhes logo abaixo.
// Overlay: uma aberta por vez; janela completa: várias. Fica salvo em config.gemas_abertas.
function gemasAbertas() {
  const a = S.est.config.gemas_abertas || {};
  return S.modo === 'overlay' ? (a.overlay ? [a.overlay] : []) : (a.completo || []);
}
function alternarGema(nome) {
  const a = { completo: [], overlay: null, ...(S.est.config.gemas_abertas || {}) };
  if (S.modo === 'overlay') a.overlay = a.overlay === nome ? null : nome;
  else a.completo = a.completo.includes(nome) ? a.completo.filter((x) => x !== nome) : [...a.completo, nome];
  cfg({ gemas_abertas: a });
}
function gemaDetalhe(x) {
  const g = S.b.gemas || {};
  const info = g.suportes_info || {};
  const set = x.set || 'set não informado';
  const linha = (nome, d) => `<div class="gd-l">${ico(nome, 's')}<div class="gd-t"><div><b>${esc(nome)}</b> <span class="badge">${esc(set)}</span></div>`
    + `<div class="gd-d" title="${esc(d || '')}">${d ? esc(d) : '<span class="mut">sem descrição</span>'}</div></div></div>`;
  let h = '<div class="gd">' + linha(x.nome, x.descricao);
  const sups = x.suportes || [];
  if (!sups.length) h += '<div class="gd-l vazio">— suportes: não informado no guia</div>';
  for (const s of sups) h += /^\(/.test(s) ? `<div class="gd-l vazio">— vazio <span class="mut">${esc(s)}</span></div>` : linha(s, info[s]?.descricao);
  return h + `<div class="gd-f"><b>Para que serve na build:</b> ${x.funcao ? fmt(x.funcao) : '<span class="mut">não informado no guia</span>'}</div></div>`;
}
function gemasCompactas() {
  const g = S.b.gemas || {};
  const nomes = g.overlay || (g.habilidades || []).map((x) => x.nome);
  const abertas = gemasAbertas();
  return nomes.map((n) => (g.habilidades || []).find((x) => x.nome === n) || { nome: n, suportes: [] })
    .map((x) => {
      const ab = abertas.includes(x.nome);
      return `<div class="ov-gema${ab ? ' aberta' : ''}">${ico(x.nome, 'm')}${(x.suportes || []).filter((s) => !/^\(/.test(s)).map((s) => ico(s, 'xs')).join('')}`
        + `<span class="nm">${esc(x.nome)}</span><button class="seta-g" data-acao="gema-det" data-g="${esc(x.nome)}" aria-expanded="${ab}" title="${ab ? 'Fechar' : 'Ver'} detalhes">${ab ? '▾' : '▸'}</button></div>`
        + (ab ? gemaDetalhe(x) : '');
    }).join('');
}
const lista = (itens, pref, ordenada) => `<${ordenada ? 'ol' : 'ul'}>${(itens || []).map((t, i) => `<li id="k-${pref}-${i}">${fmt(t)}</li>`).join('')}</${ordenada ? 'ol' : 'ul'}>`;

// ---------------------------------------------------------------- abas
function abas() {
  const a = [['agora', 'Agora']];
  for (const ato of S.b?.atos || []) a.push([ato.id, ato.nome]);
  a.push(['gemas', 'Gemas'], ['asc', 'Ascendência'], ['arvore', 'Árvore'], ['equip', 'Equipamento'], ['rot', 'Rotação'], ['novas', 'Novidades 1.0']);
  return a;
}
function renderAbas() {
  $('#abas').innerHTML = abas().map(([id, nome]) => {
    let extra = '';
    const ato = (S.b?.atos || []).find((x) => x.id === id);
    if (ato) { const [ok, tot] = contar(ato); if (tot) extra = `<small>${ok}/${tot}</small>`; }
    const vivo = id === S.ato && S.area ? ' vivo' : '';
    return `<button role="tab" class="${vivo}" data-aba="${id}" aria-selected="${S.aba === id}">${esc(nome)}${extra}</button>`;
  }).join('');
}

const R = {};
R.agora = () => {
  const { ato, aqui, resto, prox } = proximos();
  const a = S.area;
  let h = `<h1>${esc(S.b.nome)}</h1><div class="mut">${esc(S.b.subtitulo || '')}${S.b.url ? ` · <a href="${esc(S.b.url)}" target="_blank" rel="noreferrer">guia original</a>` : ''}</div>`;
  h += `<p>${fmt(S.b.resumo || '')}</p>`;
  h += avisosNivelHtml();
  h += ocrHtml();
  if (a) {
    const nv = nivelPersonagem();
    if (nivelSuspeito()) h += `<div class="mut aviso-suspeito" data-acao="aba-ajustes">⚠ ${AVISO_NIVEL}</div>`;
    h += `<div class="card status">${nv ? `Você está no <b>nível ${nv}</b>` : 'Você está'} em <b>${esc(a.area)}</b>`
      + `${a.nivel ? ` <span class="mut">(área nível ${a.nivel}, ${esc(ato?.nome || '')})</span>` : ''}`
      + `${prox ? `, próximo objetivo: ${fmt(prox.it.texto)}` : '.'}</div>`;
  } else if (DESK && !S.est.config.client_txt) {
    h += `<div class="card pend">Detecção automática de área desligada. <button data-acao="aba-ajustes">Escolher Client.txt</button></div>`;
  } else if (DESK) {
    h += `<div class="card pend">Aguardando você entrar numa área no jogo…</div>`;
  }
  h += '<h2>Próximo objetivo</h2>';
  h += prox ? `<div class="card destaque">${ck(prox.k, prox.it)}<div class="mut">${esc(prox.sec.titulo)}</div></div>`
    : `<div class="card pend">${ato?.pendente ? esc(ato.pendente) : 'Tudo marcado neste ato. 🎉'}</div>`;
  const aquiResto = aqui.filter((p) => p !== prox);
  if (aquiResto.length) h += `<h2>Também nesta área</h2><div class="card">${aquiResto.map((p) => ck(p.k, p.it)).join('')}</div>`;
  const sel = `<select id="sel-ato">${(S.b.atos || []).map((x) => `<option value="${x.id}"${x.id === ato?.id ? ' selected' : ''}>${esc(x.nome)}</option>`).join('')}</select>`;
  const prox5 = resto.filter((p) => p !== prox).slice(0, 6);
  h += `<h2>Próximos passos ${sel}</h2>`;
  h += prox5.length ? `<div class="card">${prox5.map((p) => ck(p.k, p.it)).join('')}</div>` : `<div class="card pend">Nada pendente aqui.</div>`;
  h += `<h2>Gemas atuais</h2><div class="card">${gemasCompactas()}</div>`;
  h += sessaoHtml();
  if ((S.b.faltando || []).length) h += `<details class="card"><summary>Dados que faltam nesta build (${S.b.faltando.length})</summary>${lista(S.b.faltando, 'falta')}</details>`;
  return h;
};
function renderAto(ato) {
  let h = `<h1>${esc(ato.nome)}</h1>`;
  if (ato.pendente) h += `<div class="card pend">${esc(ato.pendente)}</div>`;
  for (const sec of ato.secoes || []) {
    h += `<h2>${esc(sec.titulo)}</h2>`;
    if (sec.tipo === 'checklist') h += `<div class="card">${sec.itens.map((it) => ck(`${ato.id}/${sec.id}/${it.id}`, it)).join('')}</div>`;
    else h += `<div class="card">${lista(sec.itens, `${ato.id}-${sec.id}`, sec.tipo === 'ordenada')}</div>`;
    if (sec.nota) h += `<p class="mut">${fmt(sec.nota)}</p>`;
  }
  if (!(ato.secoes || []).length && (ato.areas || []).length) h += `<p class="mut">Áreas usadas na detecção: ${ato.areas.map(esc).join(' · ')}</p>`;
  return h;
}
// ---------------------------------------------------------------- nível, sessão, OCR
function nivelPersonagem() {
  return S.est?.config?.nivel_manual || S.sessao?.nivel || null;
}
function avisosNivelHtml() {
  return S.avisosNivel.map((a, i) => `<div class="card aviso-nivel" data-acao="ok-nivel" data-i="${i}" title="Clique para dispensar">`
    + `⬆ <b>Nível ${a.nivel}</b>: `
    + (a.nomes.length ? `liberou ${a.nomes.map((n) => `<span class="inl">${ico(n, 'xs')}<b>${esc(n)}</b></span>`).join(', ')}`
      + ` <span class="mut">(gema não lapidada nível ${a.niveis.join('/')})</span>` : '')
    + (a.meta ? `${a.nomes.length ? '<br>' : ''}<span class="meta${a.abaixo ? ' abaixo' : ''}">${esc(a.meta)}</span>` : '')
    + '</div>').join('');
}
// "metas_de_nivel" da build: nível sugerido para o chefe final do ato em que você está
function metaDoAto(nivel, anterior) {
  const n = Number(String(S.ato || '').replace(/\D/g, ''));
  const m = (S.b.metas_de_nivel || []).find((x) => x.ato === n);
  if (!m) return null;
  const [min, max] = String(m.nivel_sugerido).split(/[-–]/).map(Number);
  const faixa = max && max !== min ? `${min}–${max}` : `${min}`;
  const chefe = /^the\s/i.test(m.chefe_final) ? m.chefe_final : `o ${m.chefe_final}`;
  if (nivel < min) return { meta: `Você está abaixo do nível sugerido para ${chefe} (${faixa}).`, abaixo: true };
  if (anterior != null && anterior < min) return { meta: `Chegou ao nível sugerido para ${chefe} (${faixa}).`, abaixo: false };
  return null;
}
function onNivel(ev) {
  if (!ev) return;
  S.sessao = { ...(S.sessao || {}), nivel: ev.nivel, personagem: ev.nome, classe: ev.classe };
  const ant = ev.anterior;
  if (!ev.inicial && S.b && (ant == null || ev.nivel > ant)) {
    const tab = (S.b.gemas || {}).niveis || {};
    const de = ant == null ? ev.nivel : ant + 1;
    const nomes = Object.keys(tab).filter((n) => tab[n] >= de && tab[n] <= ev.nivel);
    const meta = metaDoAto(ev.nivel, ant);
    if (nomes.length || meta) S.avisosNivel.unshift({ nivel: ev.nivel, nomes, niveis: [...new Set(nomes.map((n) => tab[n]))], ...(meta || {}) });
    S.avisosNivel = S.avisosNivel.slice(0, 3);
  }
  if (S.modo === 'overlay') renderOverlay(); else if (S.aba === 'agora') render(); else atualizarStatus();
}
function dur(ms) {
  const m = Math.floor(ms / 60000);
  if (m < 1) return Math.max(0, Math.round(ms / 1000)) + 's';
  return m >= 60 ? `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, '0')}min` : `${m}min`;
}
function resumoSessao() {
  const s = S.sessao;
  if (!s) return null;
  const agora = Date.now();
  const porArea = new Map(), porAto = new Map();
  for (const v of s.visitas || []) {
    const d = (v.fim || agora) - v.ini;
    porArea.set(v.area, (porArea.get(v.area) || 0) + d);
    const id = atoDaArea(v);
    const nome = id ? atoPorId(id).nome : 'Outros (esconderijo, mapas…)';
    porAto.set(nome, (porAto.get(nome) || 0) + d);
  }
  return { total: agora - s.inicio, porArea: [...porArea].sort((a, b) => b[1] - a[1]), porAto: [...porAto], mortes: s.mortes || [] };
}
function sessaoHtml() {
  const r = resumoSessao();
  if (!r || !DESK && !r.porArea.length) return '';
  const m = r.mortes.length;
  let h = `<h2>Sessão <button class="mini" data-acao="reiniciar-sessao">Zerar</button></h2><div class="card">`;
  h += `<div>⏱ ${dur(r.total)} · ☠ ${m} morte${m === 1 ? '' : 's'} · ${r.porArea.length} área${r.porArea.length === 1 ? '' : 's'}</div>`;
  if (m) h += `<div class="mut">Mortes: ${r.mortes.map((x) => esc(x.area || '?')).join(' · ')}</div>`;
  if (r.porAto.length) h += `<table class="tab"><tr><th>Ato</th><th>Tempo</th></tr>${r.porAto.map(([n, d]) => `<tr><td>${esc(n)}</td><td>${dur(d)}</td></tr>`).join('')}</table>`;
  if (r.porArea.length) h += `<details><summary>Tempo por área</summary><table class="tab">${r.porArea.map(([n, d]) => {
    const mm = r.mortes.filter((x) => x.area === n).length;
    return `<tr><td>${esc(n)}</td><td>${dur(d)}</td><td>${mm ? '☠ ' + mm : ''}</td></tr>`;
  }).join('')}</table></details>`;
  return h + '<p class="mut">Os tempos são atualizados quando você troca de área ou abre esta aba.</p></div>';
}
const PALAVRAS_FRACAS = new Set(['depois', 'para', 'pegue', 'mate', 'fale', 'entre', 'volte', 'com', 'uma', 'nos', 'nas', 'das', 'dos', 'opcional', 'grande', 'pequenos']);
function aplicarOcr(linhas) {
  const ato = atoPorId(S.ato);
  const ls = linhas.map(norm);
  const feito = /(conclu|complet|recompensa|reward|done|finaliz)/;
  const marcados = [];
  for (const p of pendentes(ato)) {
    const toks = [...new Set(norm(plain(p.it.texto)).split(' ').filter((w) => w.length >= 5 && !PALAVRAS_FRACAS.has(w)))];
    if (!toks.length) continue;
    for (const l of ls) {
      if (!feito.test(l)) continue;
      if (toks.filter((t) => l.includes(t)).length >= Math.min(2, toks.length)) { marcados.push(p.k); break; }
    }
  }
  marcados.forEach((k) => { prog().checks[k] = true; });
  if (marcados.length) salvarProg();
  S.ocr = { linhas, marcados };
}
function ocrHtml() {
  const o = S.ocr;
  if (!o) return '';
  if (o.lendo) return '<div class="card pend">Lendo a tela…</div>';
  if (o.erro) return `<div class="card alerta">Leitura de tela: ${esc(o.erro)}</div>`;
  let h = `<h2>Leitura da tela (missões) <button class="mini" data-acao="ocr-fechar">Fechar</button></h2><div class="card">`;
  h += o.marcados.length
    ? `<div>Marquei ${o.marcados.length} item(ns) como feito(s). <button class="mini" data-acao="ocr-desfazer">Desfazer</button></div>`
    : '<div class="mut">Nenhum objetivo reconhecido como concluído.</div>';
  h += `<details><summary>Texto lido (${o.linhas.length} linhas)</summary><ul>${o.linhas.map((l) => `<li>${esc(l)}</li>`).join('')}</ul></details></div>`;
  return h;
}

// ---------------------------------------------------------------- itens
const NOMES_PESO = { muito_alto: 'Muito alto', alto: 'Alto', medio: 'Médio', baixo: 'Baixo', zero: 'Zero' };
function statsHtml(it) {
  const p = S.itens?.pesos?.stats || {};
  return Object.entries(it.stats || {}).filter(([, v]) => v).map(([k, v]) => `<span class="badge">${esc(p[k]?.rotulo || k)} ${Math.round(v * 10) / 10}</span>`).join(' ');
}
function itemCard(it, extra = '') {
  const req = [it.nivel_req ? `nível ${it.nivel_req}` : '', ...['For', 'Des', 'Int'].map((n, i) => (it.req[i] ? `${it.req[i]} ${n}` : ''))].filter(Boolean).join(', ');
  return `<div><b>${esc(it.nome)}</b>${it.base && it.base !== it.nome ? ` <span class="mut">${esc(it.base)}</span>` : ''} <span class="badge">${esc(it.classe)}</span>${extra}</div>`
    + `${req ? `<div class="mut">Requer ${esc(req)}</div>` : ''}<div>${statsHtml(it)}</div>`;
}
function itensHtml() {
  const I = S.itens;
  if (!I) return '';
  let h = '<h2>Comparação de itens (Ctrl+C no jogo)</h2>';
  if (!S.est.config.itens_ativo) h += '<div class="card pend">Desligada no ⚙.</div>';
  const u = I.ultimo;
  if (u) {
    const r = u.resultado;
    h += `<div class="card"><div class="seta-ui ${esc(r.cor)}"><span class="sim">${esc(r.simbolo)}</span><div><b>${esc(r.titulo)}</b>`
      + `${r.linhas.map((l) => `<div>${esc(l)}</div>`).join('')}</div></div>${itemCard(u.item)}`
      + `<div class="campo"><button class="pri" data-acao="equipar">Marcar como equipado (Ctrl+Shift+E)</button></div></div>`;
  } else {
    h += '<div class="card pend">Passe o mouse num item no jogo e aperte Ctrl+C. A seta aparece ao lado do cursor.</div>';
  }
  h += '<h2>Itens equipados</h2><div class="card">';
  h += I.espacos.map((e) => {
    const it = I.equipados[e.id];
    return `<div class="lin eq"><span class="esp">${esc(e.nome)}</span>${it ? `<div class="f1">${itemCard(it)}</div><button class="mini" data-acao="remover-eq" data-v="${e.id}" title="Remover">✕</button>` : '<span class="mut">—</span>'}</div>`;
  }).join('');
  h += '</div>';
  h += `<details class="card"><summary>Testar com o texto de um item</summary><textarea id="txt-item" rows="8" placeholder="Cole aqui o texto copiado do jogo (Ctrl+C)"></textarea>`
    + '<div class="campo"><button data-acao="avaliar-item">Avaliar</button></div></details>';
  // pesos
  const P = I.pesos || {};
  h += `<h2>Pesos dos itens <button class="mini" data-acao="pesos-padrao">Voltar aos da build</button></h2><div class="card"><table class="tab pesos"><tr><th>Atributo</th><th>Peso</th><th title="Quanto vale 1 ponto de nota">Unidade</th><th>Onde conta</th></tr>`;
  h += Object.entries(P.stats || {}).map(([k, st]) => `<tr><td>${esc(st.rotulo || k)}${st.teto ? ` <span class="mut">(até ${st.teto}%)</span>` : ''}${st.apos_nivel ? ` <span class="mut">(${esc(NOMES_PESO[st.apos_nivel.peso] || '')} após nv ${st.apos_nivel.nivel})</span>` : ''}</td>`
    + `<td><select data-peso="${k}">${Object.keys(P.niveis || NOMES_PESO).map((n) => `<option value="${n}"${n === st.peso ? ' selected' : ''}>${NOMES_PESO[n] || n}</option>`).join('')}</select></td>`
    + `<td><input type="number" min="0.1" step="any" data-unidade="${k}" value="${st.unidade}"></td><td class="mut">${esc((st.espacos || ['todos']).join(', '))}</td></tr>`).join('');
  h += `</table>${P.nota ? `<p class="mut">${esc(P.nota)}</p>` : ''}<p class="mut">Arma principal aceita: ${esc((P.armas_principais || []).join(', ') || 'qualquer')}. Outra arma = “não serve”.</p></div>`;
  return h;
}
function onItens(v) {
  S.itens = v;
  if (S.modo !== 'overlay' && S.aba === 'equip') render();
}
async function salvarPesos(novos) {
  S.itens = await invoke('salvar_pesos', { id: S.bid, pesos: novos });
  render();
}

R.gemas = () => {
  const g = S.b.gemas || {};
  let h = `<h2>Habilidades e suportes</h2>${(g.habilidades || []).map(gemaLinha).join('')}`;
  if (g.nota_habilidades) h += `<p class="mut">${fmt(g.nota_habilidades)}</p>`;
  if ((g.espirito || []).length) {
    h += '<h2>Gemas de Espírito</h2>' + g.espirito.map((e, i) => `<div class="card gema" id="k-esp-${i}"><div class="nome">${ico(e.nome, 'g')}<div><strong>${esc(e.nome)}</strong>`
      + `${e.custo ? `<span class="badge verde">${e.custo} espírito</span>` : ''}<div>${fmt(e.texto || '')}</div></div></div>`
      + `${(e.suportes || []).length ? `<div class="links"><span class="elo"></span>${e.suportes.map((s) => `<span class="sup">${ico(s, 's')}<span>${esc(s)}</span></span>`).join('')}</div>` : ''}</div>`).join('');
  }
  return h;
};
R.asc = () => {
  const a = S.b.ascendencia || {};
  let h = `<h2>Ordem da ascendência${S.b.classe_ascendencia ? ` · ${esc(S.b.classe_ascendencia)}` : ''}</h2>`;
  h += (a.ordem || []).map((o, i) => `<div class="card asc" id="k-asc-${i}"><div class="pts">Pontos ${esc(o.pontos)}</div>`
    + `<div class="nos">${(o.nos || []).map((n) => ico(n, 'n')).join('')}</div>`
    + `<div><b>${(o.nos || []).map(esc).join(' → ')}</b>${o.fixo ? '<span class="badge ouro">fixo</span>' : ''}<div class="mut">${fmt(o.texto || '')}</div></div></div>`).join('');
  if (a.alerta) h += `<div class="card alerta">⚠ ${fmt(a.alerta)}</div>`;
  if ((a.defesas || []).length) h += `<h2>Defesas</h2><div class="card">${lista(a.defesas, 'def')}</div>`;
  return h;
};
R.arvore = () => {
  const a = S.b.arvore || {};
  let h = '<h2>Árvore passiva</h2>';
  if (a.pontos) h += `<div class="card">${fmt(a.pontos)}</div>`;
  if ((a.dicas || []).length) h += `<h2>Dicas</h2><div class="card">${lista(a.dicas, 'arv')}</div>`;
  h += '<h2>Notáveis</h2>';
  h += (a.notaveis || []).length
    ? `<div class="card">${a.notaveis.map((n) => `<div class="lin">${ico(typeof n === 'string' ? n : n.nome, 'n')}<span>${fmt(typeof n === 'string' ? n : `**${n.nome}** ${n.texto || ''}`)}</span></div>`).join('')}</div>`
    : `<div class="card pend">${esc(a.pendente || 'Não informados.')}</div>`;
  return h;
};
R.equip = () => {
  const e = S.b.equipamento || {};
  let h = '<h2>Atributos por prioridade</h2>';
  h += (e.grupos || []).map((g, gi) => `<div class="card"><b>${esc(g.titulo)}</b>${(g.itens || []).map((it, i) => `<div class="lin" id="k-eq-${gi}-${i}">`
    + `<span class="ics">${(it.icones || []).map((n) => ico(n, 'm')).join('')}</span><span>${fmt(it.texto)}</span></div>`).join('')}</div>`).join('');
  if (e.nota) h += `<p class="mut">${fmt(e.nota)}</p>`;
  if (DESK) h += itensHtml();
  return h;
};
R.rot = () => {
  const r = S.b.rotacao || {};
  let h = '';
  (r.combos || []).forEach((c, i) => {
    h += `<h2 id="k-rc-${i}">${esc(c.titulo)}</h2><div class="flow">${c.passos.map((p) => `<span class="passo">${ico(p, 'm')}${esc(p)}</span>`).join('<i>→</i>')}</div>`;
    if (c.nota) h += `<p class="mut">${fmt(c.nota)}</p>`;
  });
  if ((r.mecanica || []).length) h += `<h2>Como o dano funciona</h2><div class="card">${lista(r.mecanica, 'rm', true)}${r.alerta ? `<p class="alerta">${fmt(r.alerta)}</p>` : ''}</div>`;
  return h;
};
R.novas = () => {
  const n = S.b.novidades || {};
  let h = (n.secoes || []).map((s, si) => `<h2>${esc(s.titulo)}</h2><div class="card">${lista(s.itens, 'nv-' + si)}</div>`).join('');
  if (n.fontes) h += `<p class="mut">${fmt(n.fontes)}</p>`;
  return h;
};
R.ajustes = () => {
  const c = S.est.config;
  let h = '<h2>Detecção de área (Client.txt)</h2><div class="card">';
  h += `<div>Arquivo: ${c.client_txt ? `<code>${esc(c.client_txt)}</code>` : '<span class="mut">nenhum</span>'}</div>`;
  h += logInfoHtml();
  h += '<div class="campo"><button class="pri" data-acao="escolher-log">Escolher Client.txt…</button>';
  if (c.client_txt) h += '<button data-acao="desligar-log">Desligar detecção</button>';
  h += '</div>';
  const sug = (S.est.sugestoes_log || []).filter((s) => s !== c.client_txt);
  if (sug.length) h += `<div class="mut">Encontrado neste PC:</div>${sug.map((s) => `<div class="campo"><code>${esc(s)}</code><button data-acao="usar-log" data-v="${esc(s)}">Usar</button></div>`).join('')}`;
  h += '<p class="mut">Fica em <code>…\\Path of Exile 2\\logs\\Client.txt</code>. O app só lê o fim do arquivo a cada 1,5 s; não mexe no jogo.</p></div>';

  h += personagensHtml();
  h += '<h2>Overlay</h2><div class="card">';
  h += `<div class="campo">Opacidade <input type="range" id="op-aj" min="20" max="100" step="5" value="${Math.round((c.opacidade || 0.88) * 100)}"> <span id="op-val">${Math.round((c.opacidade || 0.88) * 100)}%</span></div>`;
  h += `<div class="campo"><button class="pri" data-acao="overlay">Abrir overlay</button></div>`;
  h += `<p class="mut">Atalhos globais: <code>${esc(c.atalho_mostrar)}</code> mostra/esconde · <code>${esc(c.atalho_modo)}</code> alterna overlay/janela completa (lista completa em Itens e Leitura de tela). `
    + 'Para trocar, edite <code>config.json</code> na pasta de dados. Use o jogo em “Tela cheia em janela” para o overlay aparecer por cima.</p></div>';

  const numc = (k, v, extra = '') => `<input type="number" class="num" data-cfg="${k}" value="${v ?? ''}" ${extra}>`;
  h += abasAutoHtml();
  h += '<h2>Modo jogo</h2><div class="card">';
  h += `<label class="ck">${chk('cfg-modo-jogo', c.modo_jogo)}<span>Ligado: pausa o servidor do celular e a leitura de tela. Continuam o Client.txt, o Ctrl+C e as abas automáticas.</span></label>`;
  h += `<label class="ck">${chk('cfg-paineis-pausa', c.paineis?.pausar_modo_jogo)}<span>Pausar também as abas automáticas no Modo jogo</span></label></div>`;
  h += '<h2>Itens (Ctrl+C no jogo)</h2><div class="card">';
  h += `<label class="ck">${chk('cfg-itens', c.itens_ativo)}<span>Mostrar a seta de comparação quando eu copiar um item no jogo. O app só lê o clipboard se a janela em foco for o PoE 2.</span></label>`;
  h += `<div class="campo">Limite para ↑/↓ ${numc('limite_pct', c.limite_pct, 'min="1" max="100"')} % · Duração da seta ${numc('seta_seg', c.seta_seg, 'min="1" max="30"')} s</div>`;
  const at = c.atributos || {};
  h += `<div class="campo">Nível do personagem ${numc('nivel_manual', c.nivel_manual, 'min="1" max="100" placeholder="do log"')} <span class="mut">(vazio = usa o do Client.txt: ${esc(S.sessao?.nivel ?? '?')})</span></div>`;
  h += `<div class="campo">Seus atributos: For <input type="number" class="num" data-attr="for" value="${at.for ?? ''}"> Des <input type="number" class="num" data-attr="des" value="${at.des ?? ''}"> Int <input type="number" class="num" data-attr="int" value="${at.int ?? ''}"> <span class="mut">(vazio = não verifica)</span></div>`;
  const re = c.res_extra || {};
  h += `<div class="campo">Resistência de outras fontes (árvore, charms, penalidades): Fogo ${numc('res_extra.res_fogo', re.res_fogo)} Frio ${numc('res_extra.res_frio', re.res_frio)} Raio ${numc('res_extra.res_raio', re.res_raio)} Caos ${numc('res_extra.res_caos', re.res_caos)}</div>`;
  h += `<p class="mut">Atalhos: <code>${esc(c.atalho_equipar)}</code> marca o último item como equipado · <code>${esc(c.atalho_fixar)}</code> fixa a seta · <code>${esc(c.atalho_fechar)}</code> fecha a seta.</p></div>`;
  h += '<h2>Leitura de tela (sob comando)</h2><div class="card">';
  h += `<p>Aperte <code>${esc(c.atalho_ler_tela)}</code> no jogo: o app tira um print só da faixa direita da janela do PoE 2, lê as missões com o OCR do Windows e marca os objetivos que aparecem como concluídos. Nunca roda sozinho.</p>`;
  h += `<div class="campo"><button data-acao="ler-tela"${c.modo_jogo ? ' disabled' : ''}>Ler agora</button></div></div>`;
  h += codigosHtml();
  h += '<h2>API oficial da GGG</h2><div class="card mut">Indisponível: a GGG não está aceitando o registro de novos aplicativos (necessário para o login OAuth). Use Ctrl+Shift+E para informar seus itens equipados.</div>';

  h += '<h2>Builds</h2><div class="card">';
  h += `<p>Para adicionar uma build, coloque o arquivo <code>.json</code> nesta pasta e clique em Recarregar:</p><div class="campo"><code>${esc(S.est.pasta_dados)}\\builds</code></div>`;
  h += '<div class="campo"><button data-acao="pasta-builds">Abrir pasta de builds</button><button data-acao="recarregar">Recarregar</button></div>';
  h += '<p class="mut">Ícones extras podem ir em <code>…\\icons</code> na mesma pasta de dados (veja o README).</p></div>';

  h += '<h2>Ver no celular (mesma rede Wi-Fi)</h2><div class="card">';
  h += S.est.servidor
    ? `<div>Abra no celular: <b>${esc(S.est.servidor)}</b></div><div class="campo"><button data-acao="servidor-off">Desligar servidor</button></div>`
    : `<div class="campo"><button data-acao="servidor-on"${c.modo_jogo ? ' disabled title="Desligue o modo jogo"' : ''}>Ligar servidor local</button></div><p class="mut">Desligado por padrão. Na primeira vez o Windows pode pedir permissão no firewall (marque só “Redes privadas”).</p>`;
  h += '</div>';
  if ((S.est.avisos || []).length) h += `<h2>Avisos</h2><div class="card alerta">${lista(S.est.avisos, 'av')}</div>`;
  return h;
};

// ---------------------------------------------------------------- busca
function montarIndice() {
  const idx = [];
  const add = (aba, id, texto, onde) => idx.push({ aba, id, texto: plain(texto), n: norm(plain(texto)), onde });
  for (const ato of S.b.atos || []) for (const sec of ato.secoes || []) (sec.itens || []).forEach((it, i) => {
    if (sec.tipo === 'checklist') add(ato.id, `k-${ato.id}-${sec.id}-${it.id}`, it.texto, `${ato.nome} · ${sec.titulo}`);
    else add(ato.id, `k-${ato.id}-${sec.id}-${i}`, it, `${ato.nome} · ${sec.titulo}`);
  });
  const g = S.b.gemas || {};
  (g.habilidades || []).forEach((x, i) => add('gemas', `k-gema-${i}`, `${x.nome}: ${(x.suportes || []).join(', ')}`, 'Gemas'));
  (g.espirito || []).forEach((x, i) => add('gemas', `k-esp-${i}`, `${x.nome} (${x.custo || ''}): ${x.texto || ''}`, 'Gemas · Espírito'));
  ((S.b.ascendencia || {}).ordem || []).forEach((o, i) => add('asc', `k-asc-${i}`, `${(o.nos || []).join(', ')} — ${o.texto || ''}`, 'Ascendência'));
  ((S.b.ascendencia || {}).defesas || []).forEach((t, i) => add('asc', `k-def-${i}`, t, 'Ascendência · Defesas'));
  ((S.b.arvore || {}).dicas || []).forEach((t, i) => add('arvore', `k-arv-${i}`, t, 'Árvore'));
  ((S.b.equipamento || {}).grupos || []).forEach((gr, gi) => (gr.itens || []).forEach((it, i) => add('equip', `k-eq-${gi}-${i}`, it.texto, `Equipamento · ${gr.titulo}`)));
  ((S.b.rotacao || {}).combos || []).forEach((c, i) => add('rot', `k-rc-${i}`, `${c.titulo}: ${c.passos.join(' → ')}`, 'Rotação'));
  ((S.b.rotacao || {}).mecanica || []).forEach((t, i) => add('rot', `k-rm-${i}`, t, 'Rotação · Como o dano funciona'));
  ((S.b.novidades || {}).secoes || []).forEach((s, si) => (s.itens || []).forEach((t, i) => add('novas', `k-nv-${si}-${i}`, t, `Novidades · ${s.titulo}`)));
  S.indice = idx;
}
function renderBusca() {
  const termos = norm(S.busca).split(' ').filter(Boolean);
  const res = S.indice.filter((e) => termos.every((t) => e.n.includes(t))).slice(0, 60);
  let h = `<h2>Busca: “${esc(S.busca)}” · ${res.length} resultado(s)</h2>`;
  h += res.map((e) => `<div class="card res" data-ir="${e.aba}" data-id="${esc(e.id)}"><div class="onde">${esc(e.onde)}</div>${esc(e.texto)}</div>`).join('')
    || '<div class="card pend">Nada encontrado.</div>';
  return h;
}

// ---------------------------------------------------------------- render principal
function render() {
  if (!S.b) return;
  renderAbas();
  const el = $('#conteudo');
  let h;
  if (S.busca.length >= 2) h = renderBusca();
  else if (R[S.aba]) h = R[S.aba]();
  else { const ato = (S.b.atos || []).find((a) => a.id === S.aba); h = ato ? renderAto(ato) : R.agora(); }
  el.innerHTML = `<section>${h}</section>`;
  if (S.alvo) {
    const t = document.getElementById(S.alvo);
    if (t) { t.classList.add('achado'); t.scrollIntoView({ block: 'center' }); }
    S.alvo = null;
  }
  atualizarStatus();
}
function renderOverlay() {
  if (S.modo !== 'overlay' || !S.b) return;
  const { ato, aqui, resto, prox } = proximos();
  $('#ov-area').textContent = S.area ? `📍 ${S.area.area}` : `${ato?.nome || ''} · ${S.b.nome}`;
  const mortes = (S.sessao?.mortes || []).length;
  const nv = nivelPersonagem();
  $('#ov-area').textContent += `${nv ? ' · nv ' + nv + (nivelSuspeito() ? ' ⚠' : '') : ''}${mortes ? ' · ☠ ' + mortes : ''}`;
  if (nivelSuspeito()) $('#ov-area').title = AVISO_NIVEL;
  $('#ov-abas').innerHTML = OV_ABAS.map(([id, nome]) => `<button role="tab" data-acao="ov-aba" data-v="${id}" aria-selected="${S.ovAba === id}"${S.ovAuto && S.ovAba === id ? ' class="auto" title="Aberta pelo painel do jogo"' : ''}>${nome}</button>`).join('');
  if (S.ovAba !== 'agora') { $('#ov-corpo').innerHTML = avisosNivelHtml() + abaPainelHtml(S.ovAba); return; }
  let h = avisosNivelHtml();
  const o = S.ocr;
  if (o) h += `<div class="mut">${o.lendo ? 'Lendo a tela…' : o.erro ? '⚠ ' + esc(o.erro) : `Tela: ${o.marcados.length} objetivo(s) marcado(s)`}</div>`;
  h += '<h3>Próximo passo</h3>';
  h += prox ? `<div class="card destaque">${ck(prox.k, prox.it)}</div>` : `<div class="mut">${esc(ato?.pendente || 'Nada pendente neste ato.')}</div>`;
  const mais = [...aqui, ...resto].filter((p) => p !== prox).slice(0, 2);
  if (mais.length) h += mais.map((p) => ck(p.k, p.it)).join('');
  h += `<h3>Gemas atuais</h3>${gemasCompactas()}`;
  $('#ov-corpo').innerHTML = h;
}
// ---------------------------------------------------------------- abas automáticas do overlay
const chk = (id, v) => `<input type="checkbox" id="${id}"${v ? ' checked' : ''}>`;
const OV_ABAS = [['agora', 'Agora'], ['inventario', 'Inventário'], ['gemas', 'Gemas'], ['arvore', 'Árvore']];
const NOME_PAINEL = { inventario: 'Inventário', gemas: 'Gemas/Habilidades', arvore: 'Árvore passiva' };
const TECLA_PADRAO = { inventario: 73, gemas: 71, arvore: 80 };
function nomeTecla(vk) {
  if ((vk >= 65 && vk <= 90) || (vk >= 48 && vk <= 57)) return String.fromCharCode(vk);
  if (vk >= 112 && vk <= 123) return 'F' + (vk - 111);
  return { 32: 'Espaço', 27: 'Esc', 9: 'Tab', 13: 'Enter', 192: "'", 220: ']', 186: 'Ç' }[vk] || `tecla ${vk}`;
}
const teclaDe = (p) => (S.est.config.paineis?.teclas || {})[p] || TECLA_PADRAO[p];
function trocarAbaOverlay(aba, auto) {
  if (auto) {
    if (aba) { if (!S.ovAuto) S.ovAnterior = S.ovAba; S.ovAba = aba; S.ovAuto = true; }
    else { S.ovAba = S.ovAnterior || 'agora'; S.ovAuto = false; }
  } else { S.ovAba = aba; S.ovAnterior = aba; S.ovAuto = false; }
  $('#ov-corpo').scrollTop = 0;
  carregarAba();
}
// busca os dados da aba (só quando ela está à vista) e redesenha
async function carregarAba() {
  if (S.modo !== 'overlay') return;
  try {
    if (S.ovAba === 'inventario') S.inv = await invoke('inventario_resumo');
    if (S.ovAba === 'gemas') S.gplano = await invoke('gemas_plano', { pegas: prog().gemas_pegas || [] });
  } catch (_) { /* sem build carregada */ }
  renderOverlay();
}
function abaPainelHtml(aba) {
  if (aba === 'inventario') return inventarioHtml(S.inv);
  if (aba === 'gemas') return gemasPlanoHtml(S.gplano);
  return arvoreHtml();
}
function inventarioHtml(v) {
  if (!v) return '<div class="mut">Carregando…</div>';
  let h = '<h3>Resistências</h3><div class="inv-res">' + v.resistencias.map((r) => `<span class="${r.abaixo ? 'baixo' : ''}">${esc(r.rotulo.replace(/^res\. /, ''))} ${Math.round(r.valor)}%</span>`).join('') + '</div>';
  if (v.resistencias.some((r) => r.abaixo)) h += `<div class="mut">Em vermelho: abaixo de ${v.resistencias[0]?.teto ?? 75}% (itens marcados + ajustes do ⚙).</div>`;
  h += '<h3>Equipamento</h3>';
  for (const l of v.linhas) {
    const it = l.item;
    h += `<div class="inv-l${l.fraco ? ' fraco' : ''}">${ico(l.icone, 'm')}<div class="inv-t"><div><b>${esc(l.nome)}</b>`;
    if (it) h += ` <span class="inv-item">${esc(it.nome || it.base)}</span> <span class="badge${l.fraco ? ' verm' : ''}">nota ${String(l.nota).replace('.', ',')}</span>${l.fraco ? ' <span class="fraco-t">mais fraco</span>' : ''}`;
    h += '</div>';
    if (!l.comparavel) h += `<div class="mut">${l.dica ? fmt(l.dica) + ' · ' : ''}o Ctrl+C não compara este espaço</div>`;
    else if (!it) h += '<div class="mut">marque com Ctrl+C e depois Ctrl+Shift+E</div>';
    if (l.procure.length) h += `<div class="inv-p">procure: ${l.procure.map(esc).join(', ')}</div>`;
    h += '</div></div>';
  }
  return h;
}
function gemasPlanoHtml(v) {
  if (!v) return '<div class="mut">Carregando…</div>';
  const pegas = prog().gemas_pegas || [];
  const hab = (n) => (S.b.gemas?.habilidades || []).find((x) => x.nome === n) || { nome: n, suportes: [] };
  const abertas = gemasAbertas();
  let h = '';
  if (!v.nivel) h += '<div class="mut">Nível do personagem desconhecido: tudo aparece como "mais tarde". O nível vem do Client.txt.</div>';
  h += '<h3>Próxima Uncut Gem</h3><div class="card">';
  for (const [k, rot] of [['skill', 'Uncut Skill Gem'], ['suporte', 'Uncut Support Gem'], ['espirito', 'Uncut Spirit Gem']]) {
    const u = v.uncut[k];
    h += `<div class="gp-u">${ico(rot, 'xs')}<span>${esc(rot)} →</span>`;
    h += u ? `${ico(u.nome, 'xs')}<b>${esc(u.nome)}</b>${u.liberada ? '' : ` <span class="mut">(libera no nível ${u.nivel})</span>`}<button class="mini" data-acao="gema-pega" data-g="${esc(u.nome)}" title="Marcar que já peguei esta gema">✓ peguei</button>`
      : '<span class="mut">todas já pegas</span>';
    h += '</div>';
  }
  h += '</div>';
  const linha = (e) => {
    const ab = abertas.includes(e.nome);
    let r = `<div class="ov-gema gp${ab ? ' aberta' : ''}">${ico(e.nome, 'm')}<span class="nm">${esc(e.nome)}</span>${e.set ? `<span class="badge">${esc(e.set)}</span>` : ''}${pegas.includes(e.nome) ? '<span class="ok" title="já peguei">✓</span>' : ''}`
      + `<button class="seta-g" data-acao="gema-det" data-g="${esc(e.nome)}" aria-expanded="${ab}" title="${ab ? 'Fechar' : 'Ver'} detalhes">${ab ? '▾' : '▸'}</button></div>`;
    r += '<div class="gp-s">' + (e.suportes.length ? e.suportes.map((s) => s.vazio ? '<span class="mut">— vazio</span>'
      : `<span class="${s.liberada ? '' : 'bloq'}">→ ${ico(s.nome, 'xs')}${esc(s.nome)}${s.liberada ? '' : ` <small>nv ${s.nivel}</small>`}</span>`).join('') : '<span class="mut">suportes não informados no guia</span>') + '</div>';
    return r + (ab ? gemaDetalhe(hab(e.nome)) : '');
  };
  const g = v.grupos;
  h += `<h3>Já pode usar no seu nível${v.nivel ? ` (${v.nivel})` : ''}</h3>` + (g.ja.length ? g.ja.map(linha).join('') : '<div class="mut">nenhuma ainda</div>');
  if (v.proxima) {
    h += `<h3>Próxima a liberar (nível ${v.proxima.nivel})</h3>` + g.proxima.map(linha).join('');
    const sups = v.proxima.nomes.filter((n) => !g.proxima.some((e) => e.nome === n));
    if (sups.length) h += `<div class="mut">Suportes: ${sups.map((n) => ico(n, 'xs') + esc(n)).join(', ')}</div>`;
  }
  else if (v.nivel) h += '<div class="mut">Todas as gemas da build já liberam no seu nível.</div>';
  if (g.depois.length) h += '<h3>Mais tarde</h3>' + g.depois.map(linha).join('');
  return h;
}
function arvoreHtml() {
  const a = S.b.arvore || {};
  let h = '<h3>Nós e notáveis, em ordem</h3>';
  h += (a.notaveis || []).length ? `<ol>${a.notaveis.map((n) => `<li>${fmt(typeof n === 'string' ? n : n.nome || '')}</li>`).join('')}</ol>` : '<div class="card mut">não informado no guia</div>';
  if (a.pontos) h += `<div class="mut">${fmt(a.pontos)}</div>`;
  if ((a.dicas || []).length) h += '<h3>Dicas gerais</h3>' + lista(a.dicas, 'arv-ov');
  return h;
}
function alternarGemaPega(nome) {
  const p = prog();
  const l = p.gemas_pegas || [];
  p.gemas_pegas = l.includes(nome) ? l.filter((x) => x !== nome) : [...l, nome];
  salvarProg();
  carregarAba();
}
function abasAutoHtml() {
  const c = S.est.config.paineis || {};
  const refs = c.refs || {};
  let h = '<h2>Abas automáticas do overlay</h2><div class="card">';
  h += `<label class="ck">${chk('cfg-paineis', c.ligado !== false)}<span>Trocar a aba do overlay quando eu abrir Inventário, Gemas ou Árvore no jogo. O app só escuta (não bloqueia nem reenvia) estas teclas, e só com o PoE 2 em foco.</span></label>`;
  h += '<table class="tab-p"><tr><th>Painel</th><th>Tecla no jogo</th><th>Calibração</th></tr>';
  for (const p of ['inventario', 'gemas', 'arvore']) {
    const grav = S.gravando === p;
    h += `<tr><td>${NOME_PAINEL[p]}</td><td><kbd>${grav ? '…' : esc(nomeTecla(teclaDe(p)))}</kbd> <button class="mini" data-acao="gravar-tecla" data-p="${p}">${grav ? 'aperte a tecla agora (Esc cancela)' : 'apertar a tecla'}</button></td><td>`;
    h += refs[p] ? `✓ calibrado <button class="mini" data-acao="calibrar" data-p="${p}">refazer</button> <button class="mini" data-acao="apagar-calib" data-p="${p}">apagar</button>`
      : `<span class="mut">não</span> <button class="mini" data-acao="calibrar" data-p="${p}">calibrar</button>`;
    h += '</td></tr>';
  }
  h += '</table>';
  if (S.calib) h += `<div class="${S.calib.ok === false ? 'alerta' : 'aviso-cal'}">${esc(S.calib.msg)}${S.calib.etapa === 2 ? '' : ' <button class="mini" data-acao="cancelar-calib">cancelar</button>'}</div>`;
  h += '<p class="mut">Padrões do PoE 2: Inventário <kbd>I</kbd>, Habilidades (gemas) <kbd>G</kbd>, Árvore passiva <kbd>P</kbd>. Se você trocou no jogo, grave a sua tecla aqui (teclas do mouse não são aceitas).</p>';
  h += '<p class="mut"><b>Sem calibração</b>, a tecla alterna a aba e Esc volta para Agora. <b>Com calibração</b>, a cada tecla dos painéis, Esc, espaço ou clique fora do painel o app tira <b>um</b> print pequeno só da faixa do título e confere se o painel abriu ou fechou. Nunca em loop.</p>';
  h += '<p class="mut">Para calibrar: feche o painel no jogo, clique em <b>calibrar</b>, volte ao jogo e aperte a tecla do painel duas vezes (abre e fecha), esperando o painel aparecer. Deixe o overlay longe do topo da tela.</p>';
  return h + '</div>';
}

function atualizarStatus() {
  const st = $('#st-area');
  const nv = nivelPersonagem();
  const m = (S.sessao?.mortes || []).length;
  st.title = '';
  if (S.area) {
    const susp = nivelSuspeito(), parado = S.logMsg?.parado;
    st.textContent = `📍 ${S.area.area}${nv ? ' · nível ' + nv + (susp ? ' ⚠' : '') : ''}${m ? ' · ☠ ' + m : ''}${parado ? ' · ⚠ Client.txt parado' : ''}`;
    st.className = 'st on' + (susp || parado ? ' suspeito' : '');
    st.title = [susp && AVISO_NIVEL, parado && 'este Client.txt não está sendo atualizado (veja ⚙)'].filter(Boolean).join('\n');
  }
  else if (S.logMsg && !S.logMsg.ok) { st.textContent = '⚠ Client.txt'; st.className = 'st'; st.title = S.logMsg.msg; }
  else { st.textContent = DESK ? (S.est.config.client_txt ? 'Aguardando área…' : 'Detecção desligada') : ''; st.className = 'st'; }
}
function abrir(aba, alvo) {
  S.aba = aba; S.alvo = alvo || null;
  if (S.busca) { S.busca = ''; $('#busca').value = ''; }
  cfg({ aba });
  $('#bt-aj').setAttribute('aria-current', aba === 'ajustes');
  render();
  if (!alvo) $('#conteudo').scrollTop = 0;
}
function aplicarModo(m) {
  S.modo = m;
  document.body.classList.toggle('overlay', m === 'overlay');
  $('#ov').hidden = m !== 'overlay';
  $('#ov-op').value = Math.round((S.est.config.opacidade || 0.88) * 100);
  if (m === 'overlay') carregarAba(); else render();
}

// ---------------------------------------------------------------- eventos de dados
function onArea(ev, silencioso) {
  if (!ev || !ev.area) return;
  S.area = ev;
  const a = atoDaArea(ev);
  if (a && a !== S.ato) { S.ato = a; prog().ato = a; salvarProg(); }
  if (S.modo === 'overlay') { renderOverlay(); return; }
  if (S.busca) return;
  const ehAto = (S.b.atos || []).some((x) => x.id === S.aba);
  if (ehAto && S.aba !== S.ato && !silencioso) { abrir(S.ato); }
  else if (S.aba === 'agora' || ehAto) {
    render();
    if (ehAto) document.querySelector('label.ck.aqui')?.scrollIntoView({ block: 'center' });
  } else { renderAbas(); atualizarStatus(); }
}

async function carregarBuild(id) {
  try {
    S.b = JSON.parse(await api.build(id));
  } catch (e) {
    $('#conteudo').innerHTML = `<div class="card alerta">Não consegui abrir a build “${esc(id)}”: ${esc(e.message || e)}</div>`;
    return;
  }
  S.bid = id;
  S.ato = prog().ato || atoDaArea(S.area) || (S.b.atos || [])[0]?.id;
  if (S.area) { const a = atoDaArea(S.area); if (a) S.ato = a; }
  montarIndice();
  cfg({ build: id });
  if (DESK) S.itens = await invoke('definir_build', { id });
  document.title = `${S.b.nome} — PoE2 Build`;
  if (S.modo === 'overlay') renderOverlay(); else render();
}

function preencherBuilds() {
  const sel = $('#sel-build');
  sel.innerHTML = S.est.builds.map((b) => `<option value="${esc(b.id)}">${esc(b.nome)}${b.origem === 'usuario' ? ' (minha)' : ''}</option>`).join('');
  if (S.bid) sel.value = S.bid;
}

// ---------------------------------------------------------------- códigos de área aprendidos
// áreas da build para associar um código à mão: "Nome PT (Nome EN)" agrupadas por ato
function opcoesAreas() {
  return (S.b?.atos || []).map((ato, i) => {
    const vistos = new Set(); const ops = [];
    for (const sec of ato.secoes || []) for (const it of sec.itens || []) {
      const l = it.areas || [];
      if (!l.length || vistos.has(norm(l[0]))) continue;
      l.forEach((x) => vistos.add(norm(x)));
      ops.push([l[0], l[1] && norm(l[1]) !== norm(l[0]) ? `${l[1]} (${l[0]})` : l[0]]);
    }
    for (const x of ato.areas || []) if (!vistos.has(norm(x))) { vistos.add(norm(x)); ops.push([x, x]); }
    return `<optgroup label="${esc(ato.nome)}">${ops.map(([v, r]) => `<option value="${i + 1}|${esc(v)}">${esc(r)}</option>`).join('')}</optgroup>`;
  }).join('');
}
function codigosHtml() {
  const c = S.codigos;
  if (!DESK || !c) return '';
  const apr = c.aprendidos || {};
  const cods = Object.entries(apr.codigos || {});
  const desc = Object.entries(apr.desconhecidos || {});
  const icone = { ok: '✓', pendente: '…', conflito: '⚠' };
  let h = '<h2>Códigos de área (aprendidos do Client.txt)</h2><div class="card">';
  h += '<p class="mut">Quando o log mostra um código de área (G4_1…) que a build não tem, o app procura o nome da área na rota e guarda o par em <code>aprendidos.json</code>. Usa a mesma leitura do Client.txt; esconderijos e mapas ficam de fora.</p>';
  h += `<ul class="conf">${(c.confirmacoes || []).map((x) => `<li class="${esc(x.estado)}">${icone[x.estado] || ''} ${esc(x.texto)}</li>`).join('')}</ul>`;
  if (desc.length) {
    h += `<h3>Desconhecidos (${desc.length})</h3><div class="mut">O nome não bateu com nenhuma área da build. Escolha a área e clique em Associar.</div>`;
    const ops = opcoesAreas();
    h += desc.map(([cod, d]) => `<div class="campo desc"><code>${esc(cod)}</code> “${esc(d.nome)}” `
      + `<select id="sel-cod-${esc(cod)}"><option value="">Escolha a área…</option>${ops}</select> `
      + `<button class="mini" data-acao="associar-cod" data-v="${esc(cod)}">Associar</button> `
      + `<button class="mini" data-acao="ignorar-cod" data-v="${esc(cod)}">Ignorar</button></div>`).join('');
  }
  if (cods.length) {
    h += `<details><summary>Aprendidos (${cods.length})</summary><table class="tab"><tr><th>Código</th><th>No log</th><th>Área na build</th><th>Ato</th><th></th></tr>`
      + cods.sort((a, b) => a[0].localeCompare(b[0], undefined, { numeric: true }))
        .map(([k, v]) => `<tr><td><code>${esc(k)}</code></td><td>${esc(v.nome)}</td><td>${esc(v.area)}</td><td>${esc(v.ato)}</td><td class="mut">${v.origem === 'manual' ? 'manual' : ''}</td></tr>`).join('')
      + '</table></details>';
  } else h += '<div class="mut">Nenhum código aprendido ainda: eles aparecem conforme você entra nas áreas.</div>';
  h += '<div class="campo"><button data-acao="exportar-cod">Exportar códigos aprendidos</button></div>';
  if (S.exportCod != null) h += `<textarea id="txt-export" rows="10" readonly>${esc(S.exportCod)}</textarea><div class="mut">${esc(S.exportMsg || '')}</div>`;
  return h + '</div>';
}

// ---------------------------------------------------------------- Client.txt e personagem
const dataHora = (ms) => (ms ? new Date(ms).toLocaleString('pt-BR') : '?');
function haQuanto(ms) {
  if (!ms) return '';
  const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
  return s < 60 ? `há ${s} s` : s < 3600 ? `há ${Math.floor(s / 60)} min` : `há ${Math.floor(s / 3600)} h`;
}
function logInfoHtml() {
  const i = S.logMsg;
  if (!i) return '';
  let h = `<div class="${i.ok && !i.parado ? '' : 'alerta'}">${i.parado ? '⚠ ' : ''}${esc(i.msg)}</div>`;
  if (i.ok) {
    h += `<div class="mut">Última modificação do arquivo: ${esc(dataHora(i.modificado))} (${esc(haQuanto(i.modificado))})</div>`;
    if (i.ultima_linha) h += `<div class="mut">Última linha lida:</div><code class="linha-log">${esc(i.ultima_linha)}</code>`;
  }
  if (i.parado) {
    h += '<div class="alerta">O PoE 2 está aberto, mas este arquivo não muda há mais de 2 minutos: provavelmente não é o Client.txt que o jogo está usando.</div>';
    const sug = i.sugestoes || [];
    h += sug.length ? `<div class="mut">Outros Client.txt neste PC (o mais recente primeiro):</div>${sug.map((x) => `<div class="campo"><code>${esc(x.caminho)}</code> <span class="mut">${esc(haQuanto(x.modificado))}</span><button data-acao="usar-log" data-v="${esc(x.caminho)}">Usar</button></div>`).join('')}`
      : '<div class="mut">Não achei outro Client.txt nas pastas comuns da Steam e da versão independente. Use “Escolher Client.txt…”.</div>';
  }
  return h;
}
function personagensHtml() {
  const p = S.personagens;
  if (!DESK || !S.est.config.client_txt) return '';
  let h = '<h2>Personagem acompanhado</h2><div class="card">';
  h += '<p class="mut">O Client.txt é o mesmo para todos os personagens. O app só usa o nível e as mortes do personagem escolhido aqui.</p>';
  const auto = !p?.escolhido;
  h += `<label class="ck"><input type="radio" name="pers" data-pers=""${auto ? ' checked' : ''}><span>Automático: o último ${esc((S.b?.classes_log || [S.b?.classe || 'da classe da build'])[0])} que subiu de nível${auto && p?.ativo ? ` (agora: <b>${esc(p.ativo)}</b>)` : ''}</span></label>`;
  for (const x of p?.lista || []) {
    h += `<label class="ck"><input type="radio" name="pers" data-pers="${esc(x.nome)}"${!auto && p.escolhido === x.nome ? ' checked' : ''}>`
      + `<span><b>${esc(x.nome)}</b> · ${esc(x.classe)} · nível ${esc(x.nivel)}${x.nome === p.ativo ? ' <span class="badge ouro">acompanhando</span>' : ''}</span></label>`;
  }
  if (!(p?.lista || []).length) h += '<div class="mut">Nenhuma linha de subida de nível encontrada no log ainda.</div>';
  return h + '</div>';
}
// nível do personagem muito longe do nível da área: provavelmente é outro personagem ou outro arquivo
function nivelSuspeito() {
  const nv = nivelPersonagem();
  const na = S.area?.nivel;
  return nv && na && Math.abs(nv - na) > 15;
}
const AVISO_NIVEL = 'nível parece errado, confira o personagem em ⚙';

async function recarregarEstado() {
  S.est = await api.estado();
  S.icones = new Set(S.est.icones || []);
  S.sessao = S.est.sessao || null;
  S.itens = S.est.itens || null;
  S.codigos = S.est.codigos || null;
  S.personagens = S.est.personagens || null;
  if (S.est.config.ov_aba_teste) S.ovAba = S.est.config.ov_aba_teste; // só para testes
  if (S.est.log_info) S.logMsg = S.est.log_info;
  preencherBuilds();
}

// ---------------------------------------------------------------- interação
// desfaz uma marcação automática (fala de NPC): não volta a marcar sozinho
function desfazerAuto(k) {
  const p = prog();
  delete p.checks[k];
  if (p.auto) delete p.auto[k];
  (p.auto_nao ||= {})[k] = true;
}
function marcar(k, v) {
  if (v) prog().checks[k] = true;
  else if (prog().auto?.[k]) desfazerAuto(k);
  else delete prog().checks[k];
  salvarProg();
  if (S.modo === 'overlay') renderOverlay();
  else if (S.aba === 'agora') render();
  else {
    const l = document.getElementById('k-' + k.replace(/\//g, '-'));
    l?.classList.toggle('feito', v);
    renderAbas();
  }
}
document.addEventListener('change', (e) => {
  const t = e.target;
  if (t.matches('input[type=checkbox][data-k]')) marcar(t.dataset.k, t.checked);
  else if (t.id === 'sel-build') carregarBuild(t.value);
  else if (t.id === 'sel-ato') { S.ato = t.value; prog().ato = S.ato; salvarProg(); render(); }
  else if (t.id === 'cfg-modo-jogo') { S.est.config.modo_jogo = t.checked; if (t.checked) S.est.servidor = null; invoke('definir_modo_jogo', { ligado: t.checked }).then(render); }
  else if (t.id === 'cfg-itens') cfg({ itens_ativo: t.checked });
  else if (t.id === 'cfg-paineis' || t.id === 'cfg-paineis-pausa') {
    invoke('paineis_ajustar', { patch: { [t.id === 'cfg-paineis' ? 'ligado' : 'pausar_modo_jogo']: t.checked } }).then((v) => { S.est.config.paineis = v; });
  }
  else if (t.matches('input[data-pers]')) {
    invoke('escolher_personagem', { nome: t.dataset.pers || null }).then((v) => { S.personagens = v; S.est.config.personagem = t.dataset.pers; render(); });
  }
  else if (t.dataset.cfg) {
    const v = t.value === '' ? null : +t.value;
    const [k, sub] = t.dataset.cfg.split('.');
    if (sub) cfg({ [k]: { ...(S.est.config[k] || {}), [sub]: v || 0 } }); else cfg({ [k]: v });
  } else if (t.dataset.attr) {
    const a = { ...(S.est.config.atributos || {}) };
    if (t.value === '') delete a[t.dataset.attr]; else a[t.dataset.attr] = +t.value;
    cfg({ atributos: Object.keys(a).length ? { for: a.for || 0, des: a.des || 0, int: a.int || 0 } : null });
  } else if (t.dataset.peso || t.dataset.unidade) {
    const novos = JSON.parse(JSON.stringify(S.itens.pesos));
    const k = t.dataset.peso || t.dataset.unidade;
    if (t.dataset.peso) novos.stats[k].peso = t.value; else novos.stats[k].unidade = Math.max(0.1, +t.value || 1);
    salvarPesos(novos);
  }
});
document.addEventListener('input', (e) => {
  const t = e.target;
  if (t.id === 'op-aj' || t.id === 'ov-op') {
    const v = +t.value / 100;
    S.est.config.opacidade = v;
    if ($('#op-val')) $('#op-val').textContent = t.value + '%';
    invoke('definir_opacidade', { valor: v });
  }
});
document.addEventListener('change', (e) => { if (e.target.id === 'op-aj' || e.target.id === 'ov-op') cfg({ opacidade: +e.target.value / 100 }); });

let tBusca = 0;
$('#busca').addEventListener('input', (e) => {
  clearTimeout(tBusca);
  tBusca = setTimeout(() => { S.busca = e.target.value.trim(); render(); $('#conteudo').scrollTop = 0; }, 150);
});
document.addEventListener('keydown', (e) => {
  if (S.gravando) {
    e.preventDefault(); e.stopPropagation();
    const p = S.gravando; S.gravando = null;
    if (e.key === 'Escape' || ['Control', 'Shift', 'Alt'].includes(e.key)) { render(); return; }
    invoke('paineis_ajustar', { patch: { teclas: { [p]: e.keyCode } } }).then((v) => { S.est.config.paineis = v; render(); });
    return;
  }
  if (e.ctrlKey && e.key.toLowerCase() === 'f' && S.modo !== 'overlay') { e.preventDefault(); $('#busca').focus(); $('#busca').select(); }
  if (e.key === 'Escape' && S.busca) { S.busca = ''; $('#busca').value = ''; render(); }
});

document.addEventListener('click', async (e) => {
  const aba = e.target.closest('[data-aba]');
  if (aba) return abrir(aba.dataset.aba);
  const res = e.target.closest('.res');
  if (res) return abrir(res.dataset.ir, res.dataset.id);
  const b = e.target.closest('[data-acao]');
  if (!b) return;
  switch (b.dataset.acao) {
    case 'aba-ajustes': abrir('ajustes'); break;
    case 'escolher-log': {
      const p = await invoke('escolher_log');
      if (p) { S.est.config.client_txt = p; S.logMsg = null; render(); }
      break;
    }
    case 'usar-log':
      await invoke('definir_log', { caminho: b.dataset.v });
      S.est.config.client_txt = b.dataset.v; S.logMsg = null; render(); break;
    case 'desligar-log':
      await invoke('definir_log', { caminho: '' });
      S.est.config.client_txt = null; S.area = null; S.logMsg = null; render(); break;
    case 'overlay': invoke('definir_modo', { modo: 'overlay' }); break;
    case 'ov-aba': trocarAbaOverlay(b.dataset.v, false); break;
    case 'gema-pega': alternarGemaPega(b.dataset.g); break;
    case 'gravar-tecla': S.gravando = S.gravando === b.dataset.p ? null : b.dataset.p; render(); break;
    case 'calibrar':
      await invoke('calibrar_painel', { painel: b.dataset.p });
      S.calib = { painel: b.dataset.p, etapa: 0, msg: `${NOME_PAINEL[b.dataset.p]}: com o painel FECHADO, volte ao jogo e aperte ${nomeTecla(teclaDe(b.dataset.p))} para abrir; espere aparecer e aperte de novo para fechar.` };
      render(); break;
    case 'cancelar-calib': await invoke('cancelar_calibracao'); S.calib = null; render(); break;
    case 'apagar-calib': S.est.config.paineis = await invoke('apagar_calibracao', { painel: b.dataset.p }); render(); break;
    case 'gema-det': alternarGema(b.dataset.g); if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'desfazer-auto': e.preventDefault(); desfazerAuto(b.dataset.k); salvarProg(); if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'ok-nivel': S.avisosNivel.splice(+b.dataset.i, 1); if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'reiniciar-sessao': S.sessao = await invoke('reiniciar_sessao'); render(); break;
    case 'ler-tela': invoke('ler_tela_agora'); break;
    case 'ocr-fechar': S.ocr = null; render(); break;
    case 'ocr-desfazer': (S.ocr?.marcados || []).forEach((k) => delete prog().checks[k]); S.ocr.marcados = []; salvarProg(); render(); break;
    case 'equipar': S.itens = await invoke('equipar_ultimo'); render(); break;
    case 'remover-eq': S.itens = await invoke('remover_equipado', { espaco: b.dataset.v }); render(); break;
    case 'pesos-padrao': salvarPesos(null); break;
    case 'avaliar-item':
      try { S.itens = await invoke('avaliar_item', { texto: $('#txt-item').value }); render(); }
      catch (err) { alert(err); }
      break;
    case 'associar-cod': {
      const v = document.getElementById('sel-cod-' + b.dataset.v)?.value;
      if (!v) break;
      const i = v.indexOf('|');
      await invoke('associar_codigo', { codigo: b.dataset.v, ato: +v.slice(0, i), area: v.slice(i + 1) });
      break;
    }
    case 'ignorar-cod': await invoke('ignorar_codigo', { codigo: b.dataset.v }); break;
    case 'exportar-cod': {
      S.exportCod = await invoke('exportar_codigos');
      try { await navigator.clipboard.writeText(S.exportCod); S.exportMsg = 'Copiado. Cole no JSON da build (cada bloco substitui o "codigos" do ato).'; }
      catch (_) { S.exportMsg = 'Selecione o texto acima e copie (Ctrl+C).'; }
      render(); break;
    }
    case 'pasta-builds': invoke('abrir_pasta_builds'); break;
    case 'recarregar': await recarregarEstado(); await carregarBuild(S.bid); break;
    case 'servidor-on':
    case 'servidor-off':
      try { S.est.servidor = await invoke('servidor', { ligar: b.dataset.acao === 'servidor-on' }); }
      catch (err) { S.est.avisos = [...(S.est.avisos || []), 'Servidor: ' + err]; }
      render(); break;
  }
});
$('#bt-overlay').addEventListener('click', () => invoke('definir_modo', { modo: 'overlay' }));
$('#ov-full').addEventListener('click', () => invoke('definir_modo', { modo: 'completo' }));
$('#ov-x').addEventListener('click', () => invoke('esconder'));
$('#ov-grip').addEventListener('mousedown', (e) => {
  e.preventDefault();
  T?.window.getCurrentWindow().startResizeDragging('SouthEast');
});

// ---------------------------------------------------------------- início
(async function iniciar() {
  try {
    await recarregarEstado();
  } catch (e) {
    $('#conteudo').innerHTML = `<div class="card alerta">Erro ao iniciar: ${esc(e.message || e)}</div>`;
    return;
  }
  if (!DESK) { $('#bt-overlay').hidden = true; $('#bt-aj').hidden = true; }
  const c = S.est.config;
  S.aba = c.aba || 'agora';
  if (!DESK && S.aba === 'ajustes') S.aba = 'agora';
  S.area = S.est.area || null;
  const id = (S.est.builds.find((b) => b.id === c.build) || S.est.builds[0])?.id;
  if (!id) { $('#conteudo').innerHTML = '<div class="card alerta">Nenhuma build encontrada na pasta builds/.</div>'; return; }
  S.modo = S.est.modo || 'completo';
  aplicarModo(S.modo);
  await carregarBuild(id);
  if (S.area) onArea(S.area, true);

  if (DESK) {
    T.event.listen('area', (e) => onArea(e.payload));
    T.event.listen('modo', (e) => aplicarModo(e.payload));
    T.event.listen('log-status', (e) => {
      S.logMsg = e.payload;
      if (S.aba === 'ajustes' && S.modo !== 'overlay') render(); else atualizarStatus();
    });
    T.event.listen('nivel', (e) => { onNivel(e.payload); if (S.ovAba === 'gemas' || S.ovAba === 'inventario') carregarAba(); });
    T.event.listen('personagens', (e) => { S.personagens = e.payload; if (S.aba === 'ajustes' && S.modo !== 'overlay') render(); });
    T.event.listen('sessao', (e) => {
      S.sessao = e.payload;
      if (S.modo === 'overlay') renderOverlay(); else if (S.aba === 'agora') render(); else atualizarStatus();
    });
    T.event.listen('itens', (e) => { onItens(e.payload); if (S.ovAba === 'inventario') carregarAba(); });
    T.event.listen('painel', (e) => trocarAbaOverlay(e.payload.painel, true));
    T.event.listen('calibracao', (e) => {
      const c = e.payload;
      S.calib = c;
      if (c.paineis) S.est.config.paineis = c.paineis;
      if (S.modo !== 'overlay' && S.aba === 'ajustes') render();
    });
    T.event.listen('codigos', (e) => { S.codigos = e.payload; if (S.aba === 'ajustes' && S.modo !== 'overlay') render(); });
    T.event.listen('ocr', (e) => {
      const o = e.payload || {};
      if (o.linhas) aplicarOcr(o.linhas); else S.ocr = o;
      if (S.modo === 'overlay') renderOverlay(); else if (S.aba === 'agora') render(); else abrir('agora');
    });
    T.event.listen('modo-jogo', (e) => { S.est.config.modo_jogo = e.payload; });
    T.event.listen('progresso-externo', (e) => { S.est.progresso = e.payload || {}; if (S.modo === 'overlay') renderOverlay(); else render(); });
  } else {
    // celular: consulta a área atual a cada 3 s (só enquanto a página está visível)
    setInterval(async () => {
      if (document.hidden) return;
      try { const a = await fetch('/api/area').then((r) => r.json()); if (a && a.area && a.area !== S.area?.area) onArea(a); } catch (_) { /* offline */ }
    }, 3000);
  }
})();
})();
