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
  sessao: null, itens: null, avisosNivel: [], ocr: null, codigos: null, exportCod: null, exportMsg: null, rec: null, etapa: null, perdidas: [], versao: '', ovAba: 'agora', ovAnterior: 'agora', ovAuto: false, inv: null, gplano: null, gravando: null, calib: null,
};
const prog = () => (S.est.progresso[S.bid] ||= { checks: {}, ato: null });
const marcado = (k) => !!prog().checks[k];
let tSalvar = 0;
let tDados;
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

// ---------------------------------------------------------------- idioma
// Textos da interface ficam em ui/i18n/<idioma>.json. Nomes do jogo vêm de build.nomes {en: {pt, en}}.
// Modos: pt (tudo PT), en (tudo EN), misto (interface PT + nomes EN, padrão), misto_trad (PT + "(EN)").
let TX = {}, TXPT = {};
const t = (k, v) => {
  let s = TX[k] ?? TXPT[k] ?? k;
  if (s.includes('Ctrl+')) s = teclasAtuais(s);
  if (v) s = s.replace(/\{(\w+)\}/g, (m, n) => (v[n] ?? m));
  return s;
};

// ---------------------------------------------------------------- atalhos (1.7.1)
// Globais valem em qualquer lugar (o Windows entrega a tecla ao app); "app" só com a janela do app em foco;
// "jogo" são teclas do próprio jogo que o app observa (painéis) ou o Ctrl+C do item.
const ATALHO_PADRAO = {
  atalho_mostrar: 'Ctrl+Shift+B', atalho_modo: 'Ctrl+Shift+O', atalho_equipar: 'Ctrl+Shift+E',
  atalho_fixar: 'Ctrl+Shift+F', atalho_fechar: 'Ctrl+Shift+X', atalho_ler_tela: 'Ctrl+Shift+S',
  atalho_busca: 'Ctrl+F', atalho_limpar: 'Escape',
};
const ATALHOS = [
  { k: 'atalho_mostrar', onde: 'global' }, { k: 'atalho_modo', onde: 'global' },
  { k: 'atalho_equipar', onde: 'global' }, { k: 'atalho_fixar', onde: 'global' },
  { k: 'atalho_fechar', onde: 'global' }, { k: 'atalho_ler_tela', onde: 'global' },
  { k: 'atalho_busca', onde: 'app' }, { k: 'atalho_limpar', onde: 'app' },
  { p: 'inventario', onde: 'jogo' }, { p: 'gemas', onde: 'jogo' }, { p: 'arvore', onde: 'jogo' },
  { fixo: 'Ctrl+C', onde: 'jogo', d: 'at.copiar' },
];
// teclas comuns do PoE 2 (padrão do jogo): um atalho igual a elas atrapalha o jogo
const TECLAS_JOGO = {
  Q: 'hab', W: 'hab', E: 'hab', R: 'hab', T: 'hab', 1: 'frasco', 2: 'frasco', 3: 'frasco', 4: 'frasco', 5: 'frasco',
  SPACE: 'rolar', TAB: 'mapa', I: 'inventario', C: 'personagem', P: 'passivas', G: 'gemas', X: 'arma',
  ALT: 'itens', ENTER: 'chat', ESCAPE: 'menu', 'CTRL+C': 'copiar', 'CTRL+ALT+C': 'copiar', Z: 'itens', V: 'chat2',
};
const teclaAt = (k) => S.est?.config?.[k] || ATALHO_PADRAO[k];
// "ctrl+shift+b" -> "CTRL+SHIFT+B"; ordem fixa dos modificadores
function normTecla(s) {
  const ps = String(s || '').split('+').map((x) => x.trim().toUpperCase()).filter(Boolean);
  const al = { CONTROL: 'CTRL', ESC: 'ESCAPE', OPTION: 'ALT', CMD: 'SUPER', META: 'SUPER', WIN: 'SUPER' };
  const n = ps.map((x) => al[x] || x).map((x) => x.replace(/^KEY([A-Z])$/, '$1').replace(/^DIGIT(\d)$/, '$1'));
  const mods = ['CTRL', 'ALT', 'SHIFT', 'SUPER'].filter((m) => n.includes(m));
  return [...mods, ...n.filter((x) => !mods.includes(x))].join('+');
}
// tecla de um evento -> "Ctrl+Shift+B" (null se só modificador)
function teclaDoEvento(e) {
  if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph'].includes(e.key)) return null;
  let c = e.code || '';
  c = c.replace(/^Key([A-Z])$/, '$1').replace(/^Digit(\d)$/, '$1');
  if (!c) return null;
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super', c].filter(Boolean).join('+');
}
// tecla virtual dos painéis -> nome usado nos atalhos
const vkNome = (vk) => ((vk >= 65 && vk <= 90) || (vk >= 48 && vk <= 57) ? String.fromCharCode(vk)
  : vk >= 112 && vk <= 123 ? 'F' + (vk - 111) : { 32: 'SPACE', 27: 'ESCAPE', 9: 'TAB', 13: 'ENTER' }[vk] || 'VK' + vk);
function mostrarTecla(s) {
  return String(s || '').split('+').map((x) => ({ Escape: 'Esc', Space: t('tecla.espaco'), Backquote: "'" }[x] || x)).join('+');
}
// textos com o atalho padrão escrito mostram o atalho atual
let RE_PADRAO = null;
function teclasAtuais(s) {
  const c = S?.est?.config;
  if (!c) return s;
  RE_PADRAO ||= new RegExp(Object.values(ATALHO_PADRAO).filter((x) => x.includes('+')).map((x) => x.replace(/\+/g, '\\+')).join('|'), 'g');
  return s.replace(RE_PADRAO, (m) => {
    const k = Object.keys(ATALHO_PADRAO).find((x) => ATALHO_PADRAO[x] === m);
    return k && c[k] ? mostrarTecla(c[k]) : m;
  });
}
const teclaDaLinha = (a) => (a.k ? teclaAt(a.k) : a.p ? vkNome(teclaDe(a.p)) : a.fixo);
const descAtalho = (a) => (a.k ? t('at.' + a.k.slice(7)) : a.p ? t('at.painel', { painel: nomePainel(a.p) }) : t(a.d));
// conflitos de uma tecla: com outros atalhos do app e com teclas comuns do jogo
function conflitosAtalho(a, tecla) {
  const n = normTecla(tecla);
  const out = { app: [], jogo: null, semMod: false };
  for (const o of ATALHOS) {
    if (o === a || (a.k && o.k === a.k) || (a.p && o.p === a.p)) continue;
    if (normTecla(teclaDaLinha(o)) === n) out.app.push(o);
  }
  // só os globais tiram a tecla do jogo; os do app valem só com a janela do app em foco
  if (a.onde === 'global' && TECLAS_JOGO[n]) out.jogo = TECLAS_JOGO[n];
  if (a.onde === 'global' && !/^(CTRL|ALT|SUPER)\+/.test(n) && !/^F\d+$/.test(n)) out.semMod = true;
  return out;
}
function avisosAtalhoHtml(a) {
  const c = conflitosAtalho(a, teclaDaLinha(a));
  let h = '';
  if (c.app.length) h += `<div class="er">⚠ ${t('at.conflito_app', { outro: c.app.map((o) => esc(descAtalho(o))).join(', ') })}</div>`;
  if (c.jogo) h += `<div class="av">⚠ ${t('at.conflito_jogo', { acao: t('jogo.' + c.jogo) })}</div>`;
  if (c.semMod) h += `<div class="av">⚠ ${t('at.sem_mod')}</div>`;
  return h;
}
function atalhosHtml(editar) {
  let h = `<table class="tab-p atalhos"><tr><th>${t('at.tecla')}</th><th>${t('at.onde')}</th><th>${t('at.faz')}</th>${editar ? '<th></th>' : ''}</tr>`;
  for (const a of ATALHOS) {
    const grav = (a.k && S.gravAt === a.k) || (a.p && S.gravando === a.p);
    const tec = grav ? '…' : esc(mostrarTecla(teclaDaLinha(a)));
    h += `<tr><td class="tec"><kbd>${tec}</kbd></td><td class="onde">${t('at.onde.' + a.onde)}</td><td>${esc(descAtalho(a))}${editar ? avisosAtalhoHtml(a) : ''}`;
    if (editar && a.k && S.atErro?.k === a.k) h += `<div class="er">${esc(S.atErro.msg)}</div>`;
    h += '</td>';
    if (editar) {
      h += '<td class="tec">';
      if (a.k) {
        h += `<button class="mini" data-acao="gravar-atalho" data-k="${a.k}">${t(grav ? 'at.gravando' : 'aa.gravar')}</button>`;
        if (normTecla(teclaAt(a.k)) !== normTecla(ATALHO_PADRAO[a.k])) h += ` <button class="mini" data-acao="atalho-padrao" data-k="${a.k}">${t('at.padrao')}</button>`;
      } else if (a.p) {
        h += `<button class="mini" data-acao="gravar-tecla" data-p="${a.p}">${t(grav ? 'aa.gravando' : 'aa.gravar')}</button>`;
        if ((S.est.config.paineis?.teclas || {})[a.p] && S.est.config.paineis.teclas[a.p] !== TECLA_PADRAO[a.p]) h += ` <button class="mini" data-acao="tecla-padrao" data-p="${a.p}">${t('at.padrao')}</button>`;
      } else h += `<span class="mut">${t('at.fixo')}</span>`;
      h += '</td>';
    }
    h += '</tr>';
  }
  return h + '</table>';
}
function abrirAjuda(abrir = true) {
  const el = $('#ajuda');
  if (!abrir) { el.hidden = true; el.innerHTML = ''; return; }
  let h = `<div class="caixa" role="dialog" aria-label="${t('ajuda.titulo')}"><h2>${t('ajuda.titulo')} <button class="mini" data-acao="ajuda-fechar">✕</button></h2>`;
  h += atalhosHtml(false);
  h += `<p class="mut">${t('ajuda.nota')}</p>`;
  if (S.modo !== 'overlay') h += `<button data-acao="ajuda-editar">${t('ajuda.editar')}</button>`;
  el.innerHTML = h + '</div>';
  el.hidden = false;
}
async function gravarAtalho(k) {
  if (S.gravAt === k) return cancelarGravacao();
  if (S.gravAt) await cancelarGravacao(true);
  S.gravAt = k; S.atErro = null;
  if (ATALHOS.find((a) => a.k === k)?.onde === 'global') { S.atPausado = true; await invoke('pausar_atalhos', { pausar: true }); }
  render();
}
async function cancelarGravacao(semRender) {
  S.gravAt = null;
  if (S.atPausado) { S.atPausado = false; await invoke('pausar_atalhos', { pausar: false }); }
  if (!semRender) render();
}
async function salvarAtalho(k, tecla) {
  const a = ATALHOS.find((x) => x.k === k);
  S.gravAt = null;
  if (tecla != null) {
    const c = conflitosAtalho(a, tecla);
    if (c.app.length) {
      S.atErro = { k, msg: t('at.recusado_app', { tecla: mostrarTecla(tecla), outro: c.app.map(descAtalho).join(', ') }) };
      if (S.atPausado) { S.atPausado = false; await invoke('pausar_atalhos', { pausar: false }); }
      return render();
    }
  }
  const r = await invoke('definir_atalho', { chave: k, tecla });
  S.atPausado = false;
  if (r.config) S.est.config = r.config;
  S.atErro = r.ok ? null : { k, msg: t('at.erro.' + String(r.erro).split(':')[0], { tecla: mostrarTecla(tecla || ATALHO_PADRAO[k]), detalhe: r.detalhe || '' }) };
  carregarIdioma(); // títulos com teclas
  render();
}

// ---------------------------------------------------------------- aparência do overlay (1.7.1)
const fundoOv = () => (S.est.config.ov_fundo ?? 88);
// "Fundo transparente" valendo nesta execução (a troca só vale ao reiniciar)
const transpAtivo = () => S.est?.transparente_ativo !== false;
const transpPedido = () => S.est?.config?.ov_transparente !== false;
const textoOv = () => Math.max(60, S.est.config.ov_texto ?? 100);
function aplicarAparencia() {
  const b = document.body, c = S.est?.config || {};
  const tr = transpAtivo();
  b.style.setProperty('--fa0', tr ? fundoOv() / 100 : 1);
  b.style.setProperty('--tx', textoOv() / 100);
  b.classList.toggle('ov-mouse', tr && c.ov_fundo_mouse !== false);
  b.classList.toggle('ov-contorno', tr && fundoOv() < 60);
  document.documentElement.classList.toggle('ov-transp', tr && S.modo === 'overlay');
  const op = $('#ov-op');
  if (op) { op.value = tr ? fundoOv() : 100; op.disabled = !tr; op.title = t(tr ? 'aj.fundo' : 'aj.fundo.desligado'); }
}
// texto do idioma ou, se não houver chave, o texto da build
const tOu = (k, f) => TX[k] ?? TXPT[k] ?? f;
const modoIdioma = () => S.est?.config?.idioma || 'misto';
const uiEn = () => modoIdioma() === 'en';
async function carregarIdioma() {
  const ler = (f) => fetch('i18n/' + f).then((r) => r.json());
  if (!Object.keys(TXPT).length) TXPT = await ler('pt-BR.json');
  TX = uiEn() ? await ler('en.json') : TXPT;
  document.documentElement.lang = uiEn() ? 'en' : 'pt-BR';
  for (const el of document.querySelectorAll('[data-t]')) el.textContent = t(el.dataset.t);
  for (const el of document.querySelectorAll('[data-t-title]')) el.title = t(el.dataset.tTitle);
  for (const el of document.querySelectorAll('[data-t-ph]')) el.placeholder = t(el.dataset.tPh);
}
// Textos da build: { "pt": "...", "en": "..." }. Só o modo English usa "en"; os outros, "pt".
// Texto sem "en" aparece em PT e conta em S.semTraducao (vai para "Dados que faltam").
const ehTexto = (v) => v && typeof v === 'object' && !Array.isArray(v) && typeof v.pt === 'string' && Object.keys(v).every((k) => k === 'pt' || k === 'en');
const tx = (v, en = uiEn()) => (ehTexto(v) ? (en && v.en ? v.en : v.pt) : v);
function localizar(v, en, falta) {
  if (Array.isArray(v)) return v.map((x) => localizar(x, en, falta));
  if (ehTexto(v)) { if (!v.en && falta) falta.push(v.pt); return tx(v, en); }
  if (!v || typeof v !== 'object') return v;
  const o = {};
  for (const [k, x] of Object.entries(v)) {
    if (k === 'nomes') { o[k] = x; continue; }
    o[k] = localizar(x, en, falta);
    if (ehTexto(x)) o[k + '$'] = x; // o original (PT e EN) fica ao lado, para OCR e busca
  }
  return o;
}
function aplicarBuild() {
  const falta = [];
  S.b = localizar(S.raw, uiEn(), falta);
  S.semTraducao = uiEn() ? falta : [];
  if (S.semTraducao.length) (S.b.faltando ||= []).push(t('faltam.sem_traducao', { n: S.semTraducao.length }));
}
// os dois idiomas de um texto da build (OCR e busca)
const txAmbos = (v) => (ehTexto(v) ? [v.pt, v.en || ''].join(' ') : String(v ?? ''));

// forma PT ou EN de um nome -> chave em inglês (montado ao carregar a build)
let FORMAS = new Map();
function montarFormas() {
  FORMAS = new Map();
  for (const [en, n] of Object.entries(S.b?.nomes || {})) { FORMAS.set(norm(en), en); FORMAS.set(norm(n.pt), en); }
}
// nome do jogo no modo escolhido (aceita o nome em PT ou EN)
// {{Nome|plural}} usa pt_plural/en_plural (sem plural oficial, fica o singular)
function partesNome(nome, plural) {
  const en = S.b?.nomes?.[nome] ? nome : FORMAS.get(norm(nome));
  const n = en && S.b.nomes[en];
  if (!n) return null;
  return { pt: (plural && n.pt_plural) || n.pt, en: (plural && n.en_plural) || n.en };
}
function nj(nome, plural) {
  const n = partesNome(nome, plural);
  if (!n) return String(nome ?? '');
  const m = modoIdioma();
  if (m === 'pt') return n.pt;
  if (m === 'misto_trad') return n.pt !== n.en ? `${n.pt} (${n.en})` : n.en;
  return n.en;
}
// "Nome|plural" -> [nome, plural]
const marca = (s) => { const [n, f] = String(s).split('|'); return [n.trim(), (f || '').trim() === 'plural']; };
// nas tabelas de gemas: no modo misto com tradução, o inglês vai numa segunda linha menor
function njHtml(nome) {
  const n = partesNome(nome);
  if (modoIdioma() === 'misto_trad' && n && n.pt !== n.en) return `<span class="nm2">${esc(n.pt)}<small class="nm-en">${esc(n.en)}</small></span>`;
  return esc(nj(nome));
}
// gancho só para os testes de ponta a ponta (tests/*-e2e.mjs disparam o evento "poe2-teste")
document.addEventListener('poe2-teste', () => { window.__POE2_TESTE__ = { fmt: (x) => fmt(x), nj: (n, p) => nj(n, p), S, carregar: (id) => recarregarEstado().then(() => carregarBuild(id)), render: () => render() }; }, { once: true });

// os dois nomes (para a busca)
const njAmbos = (nome, plural) => { const n = partesNome(nome, plural); return n ? (n.pt !== n.en ? `${n.pt} ${n.en}` : n.en) : nome; };
const temNome = (n) => !!S.b?.nomes?.[n];
const plain = (s, ambos) => String(s || '').replace(/\*\*/g, '')
  .replace(/\{\{([^}]+)\}\}/g, (m, x) => { const [n, pl] = marca(x); return ambos ? njAmbos(n, pl) : nj(n, pl); })
  .replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (m, n, l) => (ambos ? njAmbos(n) + (l ? ' ' + l : '') : temNome(n) ? nj(n) : l || n));

function ico(nome, tam = 'm') {
  const f = slug(nome) + '.webp';
  const ini = (nome.replace(/^(the|target:)\s+/i, '').trim()[0] || '?').toUpperCase();
  const tem = S.icones.has(f);
  const img = tem ? `<img src="${api.icone(f)}" loading="lazy" decoding="async" alt="" width="64" height="64">` : '';
  return `<span class="ic ic-${tam}${tem ? '' : ' vazio'}" data-i="${esc(ini)}" title="${esc(nj(nome))}">${img}</span>`;
}
// imagem que falhar vira placeholder com a inicial (sem quebrar o layout)
document.addEventListener('error', (e) => {
  const t = e.target;
  if (t.tagName === 'IMG' && t.parentElement?.classList.contains('ic')) { t.parentElement.classList.add('vazio'); t.remove(); }
}, true);

// **negrito**, [[Nome]] / [[Nome|Rótulo]] = ícone + nome, {{Nome}} = nome do jogo no idioma escolhido
function fmt(s) {
  const tokens = [];
  const guardar = (h) => { tokens.push(h); return `\u0001${tokens.length - 1}\u0001`; };
  let x = String(s ?? '').replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (m, n, l) => {
    n = n.trim();
    return guardar(`<span class="inl">${ico(n, 'xs')}<b>${esc(temNome(n) ? nj(n) : l || n)}</b></span>`);
  }).replace(/\{\{([^}]+)\}\}/g, (m, x) => { const [n, pl] = marca(x); return guardar(esc(nj(n, pl))); });
  x = esc(x).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>');
  return x.replace(/\u0001(\d+)\u0001/g, (m, i) => tokens[+i]);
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
  for (const sec of ato?.secoes || []) if (sec.tipo === 'checklist') sec.itens.forEach((it) => { tot++; if (marcado(`${ato.id}/${sec.id}/${it.id}`)) ok++; });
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
    + (au ? ` <span class="auto" title="${esc(t('auto.motivo', { npc: au.npc, area: nj(au.area || '?') }))}">✓ ${t('auto.rotulo')}`
      + ` <button class="mini" data-acao="desfazer-auto" data-k="${esc(k)}">${t('desfazer')}</button></span>` : '')
    + '</span></label>';
}
function gemaLinha(g, i) {
  const sups = (g.suportes || []).map((s) => (/^\(/.test(s)
    ? `<span class="sup livre">${esc(s)}</span>`
    : `<span class="sup">${ico(s, 's')}<span>${esc(nj(s))}</span></span>`)).join('');
  return `<div class="card gema" id="k-gema-${i}"><div class="nome">${ico(g.nome, 'g')}<div><strong>${esc(nj(g.nome))}</strong>`
    + `${g.set ? `<span class="badge ouro">${esc(g.set)}</span>` : ''}${g.nota ? `<div class="mut">${fmt(g.nota)}</div>` : ''}</div></div>`
    + `<div class="links">${sups ? '<span class="elo"></span>' + sups : `<span class="mut">${t('gema.sem_suportes')}</span>`}</div></div>`;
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
  const set = x.set || t('gema.sem_set');
  const linha = (nome, d) => `<div class="gd-l">${ico(nome, 's')}<div class="gd-t"><div><b>${esc(nj(nome))}</b> <span class="badge">${esc(set)}</span></div>`
    + `<div class="gd-d" title="${esc(plain(d || ''))}">${d ? fmt(d) : `<span class="mut">${t('gema.sem_descricao')}</span>`}</div></div></div>`;
  let h = '<div class="gd">' + linha(x.nome, x.descricao);
  const sups = x.suportes || [];
  if (!sups.length) h += `<div class="gd-l vazio">— ${t('gema.suportes_nao_informados')}</div>`;
  for (const s of sups) h += /^\(/.test(s) ? `<div class="gd-l vazio">— ${t('vazio')} <span class="mut">${esc(s)}</span></div>` : linha(s, info[s]?.descricao);
  return h + `<div class="gd-f"><b>${t('gema.para_que_serve')}</b> ${x.funcao ? fmt(x.funcao) : `<span class="mut">${t('nao_informado')}</span>`}</div></div>`;
}
function gemasCompactas() {
  const g = S.b.gemas || {};
  const eAt = ETs()[etapaGuiaIdx()];
  const nomes = eAt ? eAt.gemas.map((x) => x.nome) : g.overlay || (g.habilidades || []).map((x) => x.nome);
  const abertas = gemasAbertas();
  const daEtapa = (n) => { const x = eAt?.gemas.find((y) => y.nome === n); const h = (g.habilidades || []).find((y) => y.nome === n); return x ? { ...(h || {}), ...x, set: x.set ? t('set_n', { n: x.set }) : null } : h; };
  return nomes.map((n) => daEtapa(n) || { nome: n, suportes: [] })
    .map((x) => {
      const ab = abertas.includes(x.nome);
      return `<div class="ov-gema${ab ? ' aberta' : ''}">${ico(x.nome, 'm')}${(x.suportes || []).filter((s) => !/^\(/.test(s)).map((s) => ico(s, 'xs')).join('')}`
        + `<span class="nm">${njHtml(x.nome)}</span><button class="seta-g" data-acao="gema-det" data-g="${esc(x.nome)}" aria-expanded="${ab}" title="${t(ab ? 'detalhes.fechar' : 'detalhes.ver')}">${ab ? '▾' : '▸'}</button></div>`
        + (ab ? gemaDetalhe(x) : '');
    }).join('');
}
const lista = (itens, pref, ordenada) => `<${ordenada ? 'ol' : 'ul'}>${(itens || []).map((t, i) => `<li id="k-${pref}-${i}">${fmt(t)}</li>`).join('')}</${ordenada ? 'ol' : 'ul'}>`;

// ---------------------------------------------------------------- barra lateral
const ehAto = (id) => (S.b?.atos || []).some((a) => a.id === id);
function abas() {
  const [ok, tot] = (S.b?.atos || []).reduce((a, ato) => { const [o, t] = contar(ato); return [a[0] + o, a[1] + t]; }, [0, 0]);
  const n = (S.b?.atos || []).length;
  return [
    ['agora', t('aba.agora'), '<span class="gl">✦</span>'],
    ['atos', t('aba.atos', { n }), '<span class="gl">❖</span>', `${ok}/${tot}`],
    ['gemas', t('aba.gemas'), `<span class="gl">${ico('Uncut Skill Gem', 'm')}</span>`],
    ['asc', t('aba.asc'), `<span class="gl">${ico(((S.b?.ascendencia?.ordem || [])[0]?.nos || ['?'])[0], 'm')}</span>`],
    ['arvore', t('aba.arvore'), `<span class="gl">${ico('Chaos Inoculation', 'm')}</span>`],
    ['equip', t('aba.equip'), `<span class="gl">${ico('Dagger', 'm')}</span>`],
    ['rot', t('aba.rot'), `<span class="gl">${ico('Blade Vortex', 'm')}</span>`],
  ].filter(([id]) => id !== 'atos' || n); // build importada de .build não tem o roteiro dos atos
}
function renderAbas() {
  const sel = (id) => (id === 'atos' ? ehAto(S.aba) : S.aba === id);
  $('#abas').innerHTML = abas().map(([id, nome, gl, extra]) => {
    const vivo = id === 'atos' && S.area ? ' vivo' : '';
    return `<button role="tab" class="${vivo}" data-aba="${id}" aria-selected="${sel(id)}">${gl}<span><span class="tx">${esc(nome)}</span>${extra ? `<small>${extra}</small>` : ''}</span></button>`;
  }).join('') + `<button role="tab" class="sec" data-aba="novas" aria-selected="${S.aba === 'novas'}"><span class="gl">✧</span>${t('aba.novas')}</button>`;
  const i = S.logMsg;
  const log = !DESK ? '' : !S.est.config.client_txt ? `<span>○ ${t('log.desligada')}</span>`
    : i?.parado ? `<span class="at">● ${t('log.parado')}</span>` : i && !i.ok ? `<span class="at">● ${t('log.erro')}</span>` : `<span class="on">● ${t('log.lendo')}</span>`;
  $('#rodape').innerHTML = `${S.versao ? 'v' + esc(S.versao) + ' · ' : ''}${log}`;
}

// ---------------------------------------------------------------- dados calculados no Rust
async function atualizarDados() {
  if (!DESK || !S.b) return;
  const p = prog();
  const checks = Object.keys(p.checks || {}).filter((k) => p.checks[k]);
  try {
    // textos da build vêm do Rust com PT e EN: escolhe o do idioma aqui
    [S.rec, S.inv, S.gplano] = (await Promise.all([
      invoke('recompensas', { checks }), invoke('inventario_resumo'), invoke('gemas_plano', { pegas: p.gemas_pegas || [] }),
    ])).map((x) => localizar(x, uiEn()));
  } catch (_) { /* sem build */ }
}
const NAO = () => `<span class="mut">${t('nao_informado')}</span>`;
const TEM_BANNER = false; // vira true quando ui/img/banner.webp existir
const SO_PC = () => `<span class="mut">${t('so_pc')}</span>`;
const numAto = (id) => Number(String(id || '').replace(/\D/g, '')) || 1;
const atoNome = (a) => (a ? t('ato', { n: numAto(a.id) }) : '');
// "**Mina Mawdun** (Mawdun Mine): Matar Rudja · chefe: **Rudja**" -> local, ação, chefe
function partesObjetivo(texto) {
  const [alvo, chefe] = String(texto || '').split(/\s*·\s*(?:chefe|boss):\s*/);
  const i = alvo.indexOf(': ');
  return i > 0 && plain(alvo.slice(0, i)).length <= 45 ? { local: alvo.slice(0, i), acao: alvo.slice(i + 2), chefe: chefe || '' } : { local: '', acao: alvo, chefe: chefe || '' };
}
// "+30 de Espírito e uma [[Uncut Spirit Gem]]: King in the Mists, em Freythorn" -> prêmio e onde
const premio = (t) => String(t || '').split(':')[0];
const ondeRec = (it) => { const a = (it.areas || [])[0]; return a ? nj(a) : plain(String(it.texto || '').split(':').slice(1).join(':').replace(/\(.*$/, '').trim()); };
function tipoRec(t) {
  // texto da build em PT ou EN
  if (/Espírito|Spirit/.test(t)) return ['esp', '✦', 'Uncut Spirit Gem'];
  if (/ascendência|ascendancy/i.test(t)) return ['asc', '♛', null];
  if (/set de armas|weapon set/.test(t)) return ['pas', '✚', null];
  if (/Vida|Life/.test(t)) return ['vida', '♥', null];
  if (/Resistência|Resistance|res\./.test(t)) return ['res', '◈', null];
  if (/Charm/.test(t)) return ['charm', '⬡', 'Ruby Charm'];
  return ['out', '•', null];
}
function itensDoAto(ato, permanentes) {
  const out = [];
  for (const sec of ato?.secoes || []) {
    if (sec.tipo !== 'checklist' || (sec.id === 'permanentes') !== !!permanentes) continue;
    for (const it of sec.itens) out.push({ k: `${ato.id}/${sec.id}/${it.id}`, it, sec });
  }
  return out;
}
function barra(rot, ob, tot, cls = '', pct) {
  const pc = pct != null ? Math.round(pct) : tot ? Math.min(100, Math.round((ob / tot) * 100)) : 0;
  return `<div class="barra-r"><div class="l"><span>${rot}</span><span>${ob} / ${tot}</span></div><div class="trilho ${cls}"><i style="width:${pc}%"></i></div></div>`;
}
function alertas() {
  const out = [];
  const nv = nivelPersonagem();
  if (S.logMsg?.parado) out.push({ c: 'rd', h: `${t('alerta.parado')} <a href="#" data-acao="aba-ajustes">${t('ver_ajustes')}</a>` });
  if (nivelSuspeito()) out.push({ c: 'at', h: esc(t('aviso.nivel_suspeito')) });
  if (nv && S.b) { const m = metaDoAto(nv, null); if (m?.abaixo) out.push({ c: 'at', h: esc(m.meta()) }); }
  if (S.inv?.equipados) {
    const baixas = S.inv.resistencias.filter((r) => r.abaixo && r.chave !== 'res_caos');
    if (baixas.length) out.push({ c: 'rd', h: `${t('alerta.res_baixa')} ${baixas.map((r) => `${esc(t('res.' + r.chave))} ${Math.round(r.valor)}%`).join(', ')} <span class="mut">(${t('alerta.res_fonte')})</span>` });
  }
  S.perdidas.forEach((p, i) => out.push({ c: 'at', h: t('alerta.perdida', { area: `<b>${esc(nj(p.area))}</b>`, premio: fmt(premio(p.texto)) })
    + ` <button class="mini" data-acao="perdida-peguei" data-i="${i}">${t('peguei')}</button> <button class="mini" data-acao="perdida-ok" data-i="${i}">ok</button>` }));
  return out;
}
// próximo ponto de ascendência: primeiro grupo da ordem ainda não ganho + onde ganhar
function proximoAsc() {
  const ord = S.b.ascendencia?.ordem || [];
  const ob = S.rec?.asc?.obtido || 0;
  const grupo = ord.find((o) => (Number(String(o.pontos).split(/\D+/).filter(Boolean).pop()) || 0) > ob);
  const it = (S.rec?.asc?.itens || []).find((x) => !x.feito);
  const onde = it ? nj((it.texto.match(/Trial of (the )?[A-Z][a-z]+/) || [plain(premio(it.texto))])[0]) : t('asc.trials_endgame');
  return grupo ? { onde, nos: grupo.nos || [], pontos: grupo.pontos } : null;
}

const R = {};
R.agora = () => {
  const { ato, aqui, resto, prox } = proximos();
  const [titulo, sub] = String(S.b.nome || '').split(/\s+—\s+/);
  let h = `<div class="banner painel ouro${TEM_BANNER ? ' arte' : ''}"><h1>${esc(titulo)}</h1>${sub ? `<div class="sub">${esc(sub)}</div>` : ''}`
    + `<div class="res">${fmt(S.b.resumo || '')}</div><div class="mut" style="position:relative">${esc(S.b.subtitulo || '')}${S.b.url ? ` · <a href="${esc(S.b.url)}" target="_blank" rel="noreferrer">${t('guia_original')}</a>` : ''}</div></div>`;
  h += avisosNivelHtml() + ocrHtml();
  if (DESK && !S.est.config.client_txt) h += `<div class="card pend">${t('agora.deteccao_desligada')} <button data-acao="aba-ajustes">${t('escolher_client')}</button></div>`;
  // próximo objetivo
  if (prox) {
    const o = partesObjetivo(prox.it.texto);
    h += `<div class="objetivo painel ouro"><div class="ex">!</div><div><div class="ob1">${t('agora.proximo_objetivo')}${o.local ? ': ' + fmt(o.local) : ''}</div>`
      + `<div class="ob2">${fmt(o.acao)}</div>${o.chefe ? `<div class="ob3">${t('chefe')}: ${fmt(o.chefe)}</div>` : ''}</div></div>`;
  } else h += `<div class="objetivo painel"><div class="ex">✓</div><div class="ob2">${ato?.pendente ? esc(ato.pendente) : t('agora.tudo_marcado')}</div></div>`;

  // missões do ato
  const todos = itensDoAto(ato, false);
  const ip = prox ? todos.findIndex((x) => x.k === prox.k) : todos.length;
  const feitos = todos.slice(0, Math.max(0, ip)).filter((x) => marcado(x.k)).slice(-2);
  const depois = todos.slice(ip + 1).filter((x) => !marcado(x.k)).slice(0, 3);
  const opc = itensDoAto(ato, true).filter((x) => !marcado(x.k)).slice(0, 2);
  const lin = (x, est) => {
    const au = prog().auto?.[x.k];
    const tx = est === 'opc' ? `${esc(ondeRec(x.it))}: ${fmt(premio(x.it.texto))}` : fmt(partesObjetivo(x.it.texto).local || x.it.texto);
    const sim = { feito: '✓', atual: '➜', prox: '○', opc: '★' }[est];
    return `<label class="mis ${est}" title="${esc(plain(x.it.texto))}"><input type="checkbox" hidden data-k="${esc(x.k)}"${marcado(x.k) ? ' checked' : ''}>`
      + `<span class="est">${sim}</span><span class="tx">${tx}</span>`
      + (au ? `<span class="auto">${t('auto.rotulo')} <button class="mini" data-acao="desfazer-auto" data-k="${esc(x.k)}">${t('desfazer')}</button></span>` : '')
      + '</label>';
  };
  let mis = feitos.map((x) => lin(x, 'feito')).join('') + (prox ? lin(prox, 'atual') : '') + depois.map((x) => lin(x, 'prox')).join('') + opc.map((x) => lin(x, 'opc')).join('');
  if (aqui.filter((p) => p !== prox).length) mis += `<div class="mut" style="margin-top:6px">📍 ${t('agora.tambem_aqui')} ${aqui.filter((p) => p !== prox).map((p) => fmt(partesObjetivo(p.it.texto).local || p.it.texto)).join(' · ')}</div>`;

  // faça agora
  let faca = '';
  const u = S.gplano?.uncut?.skill;
  faca += `<div class="faca">${ico(u ? u.nome : 'Uncut Skill Gem', 'm')}<div><div class="k">${t('faca.gema', { uncut: nj('Uncut Skill Gem') })}</div><div class="v">${u ? `<b>${esc(nj(u.nome))}</b>${u.liberada ? '' : ` <span class="mut">(${t('libera_nivel', { n: u.nivel })})</span>`}` : DESK ? t('faca.todas_pegas') : SO_PC()}</div></div></div>`;
  const pa = DESK ? proximoAsc() : null;
  faca += `<div class="faca">${ico(pa?.nos[0] || 'Maligaro\'s Workshop', 'm')}<div><div class="k">${t('faca.asc', { p: esc(pa?.pontos || '—') })}</div><div class="v">${pa ? `${esc(pa.onde)} → <b>${pa.nos.map((n) => esc(nj(n))).join(' / ')}</b>` : DESK ? t('faca.asc_ok') : SO_PC()}</div></div></div>`;
  const m0 = S.inv?.melhorias?.[0];
  faca += `<div class="faca">${ico(m0?.icone || 'Ring', 'm')}<div><div class="k">${t('aba.equip')}</div><div class="v">${m0 ? `<b>${esc(m0.nome)}</b>: ${esc(m0.motivo)}${m0.procure?.length ? ` <span class="mut">· ${t('procure')} ${esc(m0.procure[0])}</span>` : ''}` : SO_PC()}</div></div></div>`;

  // recompensas permanentes
  const r = S.rec;
  let rec = SO_PC();
  if (r) {
    rec = barra(t('rec.espirito'), r.espirito.obtido, r.espirito.total, 'azul')
      + barra(t('rec.set'), r.set.obtido, r.set.total, 'ouro')
      + barra(t('rec.asc'), r.asc.obtido, r.asc.total, 'ouro')
      + `<div class="barra-r"><div class="l"><span>${t('rec.vida')}</span><span>+${r.vida.obtido} / +${r.vida.total} · ${r.vida_pct.obtido}% / ${r.vida_pct.total}%</span></div></div>`
      + ['res_frio', 'res_raio', 'res_fogo'].map((k) => barra(t('rec.res', { tipo: t('res.' + k) }), r[k].obtido + '%', r[k].total + '%', '', r[k].total ? (r[k].obtido / r[k].total) * 100 : 0)).join('');
  }

  // linha da campanha
  const na = numAto(S.ato);
  const camp = (S.b.atos || []).map((a, i) => {
    const [ok, tot] = contar(a);
    const st = i + 1 < na ? 'feito' : i + 1 === na ? 'atual' : i + 1 === na + 1 ? 'prox' : '';
    const sim = { feito: '✓', atual: '➜', prox: '○' }[st] || '·';
    const rot = st ? t('camp.' + st) : '';
    return `<div class="camp ${st}" data-aba="${a.id}" style="cursor:pointer"><span class="est">${sim}</span><span class="tx">${esc(atoNome(a))}${rot ? ` <span class="mut">– ${rot}</span>` : ''}</span><span class="pc">${tot ? Math.round((ok / tot) * 100) : 0}%</span></div>`;
  }).join('');

  h += `<div class="grade g-agora1">`
    + `<div class="painel"><div class="tit">${t('agora.missoes', { ato: esc(atoNome(ato)) })}<span class="dir">${(() => { const [o, tt] = contar(ato); return `${o}/${tt}`; })()}</span></div>${mis || `<div class="mut">${t('nada_pendente')}</div>`}</div>`
    + `<div class="painel"><div class="tit">${t('agora.faca')}</div>${faca}</div>`
    + `<div class="painel"><div class="tit">${t('agora.recompensas')}</div>${rec}</div>`
    + `<div class="painel"><div class="tit">${t('agora.campanha')}</div>${camp}</div></div>`;

  // gemas atuais + equipamento + alertas
  const g = S.b.gemas || {};
  const eAt = ETs()[etapaGuiaIdx()];
  const atuais = eAt ? (eAt.gemas || []).map((x) => ({ ...((g.habilidades || []).find((y) => y.nome === x.nome) || {}), ...x }))
    : (g.overlay || (g.habilidades || []).map((x) => x.nome)).map((n) => (g.habilidades || []).find((x) => x.nome === n) || { nome: n, suportes: [] });
  const gem = atuais.map((x) => {
    const sups = (x.suportes || []).filter((s) => !/^\(/.test(s));
    return `<div class="ga">${ico(x.nome, 'm')}<span class="nm">${njHtml(x.nome)}</span>`
      + `<span class="sp">${sups.length ? sups.map((s) => `<span class="inl">${ico(s, 'xs')}${njHtml(s)}</span>`).join(' ') : NAO()}</span>`
      + `<span class="fn">${x.funcao ? fmt(x.funcao) : eAt ? (x.set ? t('set_n', { n: x.set }) : '') : NAO()}</span></div>`;
  }).join('');
  const al = alertas();
  h += `<div class="grade g-agora2">`
    + `<div class="painel"><div class="tit">${t('agora.gemas')}<button class="mini dir" data-aba="gemas">${eAt ? esc(eAt.nome) : t('ver_todas', { n: (g.habilidades || []).length })}</button></div>${gem}</div>`
    + `<div class="painel"><div class="tit">${t('agora.equip')}<button class="mini dir" data-aba="equip">${t('abrir')}</button></div>${S.inv ? `<div class="eq-mini">${bonecoHtml(true)}<div>${melhoriasHtml()}</div></div>` : SO_PC()}</div>`
    + `<div class="painel alertas${al.length ? '' : ' ok'}"><div class="tit">${al.length ? '⚠ ' + t('atencao') : t('alertas')}</div>`
    + (al.length ? al.map((a) => `<div class="al ${a.c}"><span class="ic-a">${a.c === 'rd' ? '!' : '⚠'}</span><span class="tx">${a.h}</span></div>`).join('') : `<div class="mut">${t('nada_avisar')}</div>`)
    + '</div></div>';
  h += `<div class="grade g-2"><div>${sessaoHtml()}</div><div>${(S.b.faltando || []).length ? `<h2>${t('faltam')}</h2><details class="card"><summary>${t('faltam.nesta', { n: S.b.faltando.length })}</summary>${lista(S.b.faltando, 'falta')}</details>` : ''}</div></div>`;
  return h;
};

// ---------------------------------------------------------------- Atos 1–6
function renderAto(ato) {
  const atual = numAto(S.ato);
  let h = `<div class="painel ouro"><div class="tit">${t('atos.progresso')}</div><div class="stepper">`;
  h += (S.b.atos || []).map((a, i) => {
    const [ok, tot] = contar(a);
    const st = i + 1 < atual ? 'feito' : i + 1 === atual ? 'atual' : '';
    const pc = tot ? Math.round((ok / tot) * 100) : 0;
    return `<button class="passo-a ${st}${a.id === ato.id ? ' sel' : ''}" data-aba="${a.id}" title="${esc(atoNome(a))}: ${ok}/${tot}"><span class="bola">${pc === 100 ? '✓' : st === 'atual' ? '◆' : i + 1}</span><span class="n">${esc(atoNome(a))}</span><span class="p">${pc}%</span></button>`;
  }).join('');
  h += '</div></div>';
  // rota e listas à esquerda; recompensas e resumo à direita
  let esq = '';
  for (const sec of ato.secoes || []) {
    if (sec.id === 'permanentes') continue;
    esq += `<div class="painel" style="margin-bottom:14px"><div class="tit">${fmt(sec.titulo)}</div>`;
    if (sec.tipo === 'checklist') esq += sec.itens.map((it) => ck(`${ato.id}/${sec.id}/${it.id}`, it)).join('');
    else esq += lista(sec.itens, `${ato.id}-${sec.id}`, sec.tipo === 'ordenada');
    if (sec.nota) esq += `<p class="mut">${fmt(sec.nota)}</p>`;
    esq += '</div>';
  }
  if (ato.pendente) esq = `<div class="card pend">${esc(ato.pendente)}</div>` + esq;
  const perm = itensDoAto(ato, true);
  let dir = `<div class="painel ouro" style="margin-bottom:14px"><div class="tit">${t('atos.recompensas', { ato: esc(atoNome(ato)) })}</div>`;
  dir += perm.length ? '<div class="recs">' + perm.map((x) => {
    const [c, sim, icn] = tipoRec(premio(x.it.texto));
    const f = marcado(x.k);
    return `<label class="rec-i${f ? ' feito' : ''}" id="k-${esc(x.k.replace(/\//g, '-'))}" title="${esc(plain(x.it.texto))}"><input type="checkbox" data-k="${esc(x.k)}"${f ? ' checked' : ''}>`
      + `${icn ? ico(icn, 'm') : `<span class="sim ${c}">${sim}</span>`}<span class="tx">${fmt(premio(x.it.texto))}<div class="mut">${esc(ondeRec(x.it))}</div></span></label>`;
  }).join('') + '</div>' : `<div class="mut">${t('atos.sem_recompensas')}</div>`;
  dir += '</div>';
  const meta = (S.b.metas_de_nivel || []).find((m) => m.ato === numAto(ato.id));
  const pr = pendentes(ato)[0];
  dir += `<div class="painel"><div class="tit">${t('atos.resumo')}</div>`
    + `<div class="faca"><div><div class="k">${t('atos.ato_atual')}</div><div class="v ouro-t">${esc(atoNome(atoPorId(S.ato)))}</div></div></div>`
    + `<div class="faca"><div><div class="k">${t('atos.objetivo', { ato: esc(atoNome(ato)) })}</div><div class="v">${pr ? fmt(partesObjetivo(pr.it.texto).acao) : t('tudo_marcado')}</div></div></div>`
    + `<div class="faca"><div><div class="k">${t('atos.nivel_chefe')}</div><div class="v">${meta ? `<b>${esc(nj(meta.chefe_final))}</b>: ${t('nivel_n', { n: esc(meta.nivel_sugerido) })}` : NAO()}</div></div></div></div>`;
  h += `<div class="grade g-2"><div>${esq}</div><div>${dir}</div></div>`;
  return h;
}
// ---------------------------------------------------------------- nível, sessão, OCR
function nivelPersonagem() {
  return S.est?.config?.nivel_manual || S.sessao?.nivel || null;
}
function avisosNivelHtml() {
  const nomesInl = (l) => l.map((n) => `<span class="inl">${ico(n, 'xs')}<b>${esc(nj(n))}</b></span>`).join(', ');
  // "Nível X: entra …" (do .build) vem primeiro e tem prioridade sobre o aviso de etapa
  return S.avisosNivel.map((a, i) => `<div class="card aviso-nivel" data-acao="ok-nivel" data-i="${i}" title="${t('clique_dispensar')}">`
    + `⬆ <b>${t('nivel_n', { n: a.nivel })}</b>: `
    + [
      (a.entra || []).length ? t('nivel.entra', { itens: nomesInl(a.entra) }) : '',
      a.nomes.length ? `${t('nivel.liberou')} ${nomesInl(a.nomes)} <span class="mut">(${t('nivel.uncut', { n: a.niveis.join('/') })})</span>` : '',
      a.meta ? `<span class="meta${a.abaixo ? ' abaixo' : ''}">${esc(a.meta())}</span>` : '',
    ].filter(Boolean).join('<br>')
    + '</div>').join('') + avisoEtapaHtml();
}
// "metas_de_nivel" da build: nível sugerido para o chefe final do ato em que você está
function metaDoAto(nivel, anterior) {
  const n = Number(String(S.ato || '').replace(/\D/g, ''));
  const m = (S.b.metas_de_nivel || []).find((x) => x.ato === n);
  if (!m) return null;
  const [min, max] = String(m.nivel_sugerido).split(/[-–]/).map(Number);
  const faixa = max && max !== min ? `${min}–${max}` : `${min}`;
  // função: o texto sai no idioma atual mesmo depois de trocar
  const txt = (k) => () => t(k, { chefe: nj(m.chefe_final), faixa });
  if (nivel < min) return { meta: txt('meta.abaixo'), abaixo: true };
  if (anterior != null && anterior < min) return { meta: txt('meta.chegou'), abaixo: false };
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
    const entra = entraNoNivel(de, ev.nivel);
    if (nomes.length || meta || entra.length) S.avisosNivel.unshift({ nivel: ev.nivel, nomes, entra, niveis: [...new Set(nomes.map((n) => tab[n]))], ...(meta || {}) });
    S.avisosNivel = S.avisosNivel.slice(0, 3);
  }
  if (S.b) verificarEtapa(ev.inicial);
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
    const nome = id ? atoNome(atoPorId(id)) : t('sessao.outros');
    porAto.set(nome, (porAto.get(nome) || 0) + d);
  }
  return { total: agora - s.inicio, porArea: [...porArea].sort((a, b) => b[1] - a[1]), porAto: [...porAto], mortes: s.mortes || [] };
}
function sessaoHtml() {
  const r = resumoSessao();
  if (!r || !DESK && !r.porArea.length) return '';
  const m = r.mortes.length;
  let h = `<h2>${t('sessao')} <button class="mini" data-acao="reiniciar-sessao">${t('zerar')}</button></h2><div class="card">`;
  h += `<div>⏱ ${dur(r.total)} · ☠ ${t(m === 1 ? 'sessao.morte' : 'sessao.mortes', { n: m })} · ${t(r.porArea.length === 1 ? 'sessao.area' : 'sessao.areas', { n: r.porArea.length })}</div>`;
  if (m) h += `<div class="mut">${t('sessao.mortes_em')} ${r.mortes.map((x) => esc(nj(x.area || '?'))).join(' · ')}</div>`;
  if (r.porAto.length) h += `<table class="tab"><tr><th>${t('sessao.ato')}</th><th>${t('sessao.tempo')}</th></tr>${r.porAto.map(([n, d]) => `<tr><td>${esc(n)}</td><td>${dur(d)}</td></tr>`).join('')}</table>`;
  if (r.porArea.length) h += `<details><summary>${t('sessao.por_area')}</summary><table class="tab">${r.porArea.map(([n, d]) => {
    const mm = r.mortes.filter((x) => x.area === n).length;
    return `<tr><td>${esc(nj(n))}</td><td>${dur(d)}</td><td>${mm ? '☠ ' + mm : ''}</td></tr>`;
  }).join('')}</table></details>`;
  return h + `<p class="mut">${t('sessao.nota')}</p></div>`;
}
const PALAVRAS_FRACAS = new Set(['depois', 'para', 'pegue', 'mate', 'fale', 'entre', 'volte', 'com', 'uma', 'nos', 'nas', 'das', 'dos', 'opcional', 'grande', 'pequenos']);
function aplicarOcr(linhas) {
  const ato = atoPorId(S.ato);
  const ls = linhas.map(norm);
  const feito = /(conclu|complet|recompensa|reward|done|finaliz)/;
  const marcados = [];
  for (const p of pendentes(ato)) {
    const toks = [...new Set(norm(plain(txAmbos(p.it.texto$ || p.it.texto), true)).split(' ').filter((w) => w.length >= 5 && !PALAVRAS_FRACAS.has(w)))];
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
  if (o.lendo) return `<div class="card pend">${t('ocr.lendo')}</div>`;
  if (o.erro) return `<div class="card alerta">${t('ocr.erro')} ${esc(o.erro)}</div>`;
  let h = `<h2>${t('ocr.titulo')} <button class="mini" data-acao="ocr-fechar">${t('fechar')}</button></h2><div class="card">`;
  h += o.marcados.length
    ? `<div>${t('ocr.marquei', { n: o.marcados.length })} <button class="mini" data-acao="ocr-desfazer">${t('desfazer')}</button></div>`
    : `<div class="mut">${t('ocr.nenhum')}</div>`;
  h += `<details><summary>${t('ocr.texto', { n: o.linhas.length })}</summary><ul>${o.linhas.map((l) => `<li>${esc(l)}</li>`).join('')}</ul></details></div>`;
  return h;
}

// ---------------------------------------------------------------- itens
const PESOS = ['muito_alto', 'alto', 'medio', 'baixo', 'zero'];
const nomePeso = (n) => tOu('peso.' + n, n);
const rotuloStat = (k, st) => tOu('stat.' + k, st?.rotulo || k);
function statsHtml(it) {
  const p = S.itens?.pesos?.stats || {};
  return Object.entries(it.stats || {}).filter(([, v]) => v).map(([k, v]) => `<span class="badge">${esc(rotuloStat(k, p[k]))} ${Math.round(v * 10) / 10}</span>`).join(' ');
}
function itemCard(it, extra = '') {
  const req = [it.nivel_req ? t('nivel_n', { n: it.nivel_req }) : '', ...['attr.for', 'attr.des', 'attr.int'].map((n, i) => (it.req[i] ? `${it.req[i]} ${t(n)}` : ''))].filter(Boolean).join(', ');
  return `<div><b>${esc(it.nome)}</b>${it.base && it.base !== it.nome ? ` <span class="mut">${esc(it.base)}</span>` : ''} <span class="badge">${esc(it.classe)}</span>${extra}</div>`
    + `${req ? `<div class="mut">${t('item.requer')} ${esc(req)}</div>` : ''}<div>${statsHtml(it)}</div>`;
}
function itensHtml() {
  const I = S.itens;
  if (!I) return '';
  let h = `<h2>${t('itens.titulo')}</h2>`;
  if (!S.est.config.itens_ativo) h += `<div class="card pend">${t('itens.desligada')}</div>`;
  const u = I.ultimo;
  if (u) {
    const r = u.resultado;
    h += `<div class="card"><div class="seta-ui ${esc(r.cor)}"><span class="sim">${esc(r.simbolo)}</span><div><b>${esc(r.titulo)}</b>`
      + `${r.linhas.map((l) => `<div>${esc(l)}</div>`).join('')}</div></div>${itemCard(u.item)}`
      + `<div class="campo"><button class="pri" data-acao="equipar">${t('itens.equipar')}</button></div></div>`;
  } else {
    h += `<div class="card pend">${t('itens.como')}</div>`;
  }
  h += `<h2>${t('itens.equipados')}</h2><div class="card">`;
  h += I.espacos.map((e) => {
    const it = I.equipados[e.id];
    return `<div class="lin eq"><span class="esp">${esc(e.nome)}</span>${it ? `<div class="f1">${itemCard(it)}</div><button class="mini" data-acao="remover-eq" data-v="${e.id}" title="${t('remover')}">✕</button>` : '<span class="mut">—</span>'}</div>`;
  }).join('');
  h += '</div>';
  h += `<details class="card"><summary>${t('itens.testar')}</summary><textarea id="txt-item" rows="8" placeholder="${t('itens.cole')}"></textarea>`
    + `<div class="campo"><button data-acao="avaliar-item">${t('itens.avaliar')}</button></div></details>`;
  // pesos
  const P = I.pesos || {};
  h += `<h2>${t('pesos.titulo')} <button class="mini" data-acao="pesos-padrao">${t('pesos.padrao')}</button></h2><div class="card"><table class="tab pesos"><tr><th>${t('pesos.atributo')}</th><th>${t('pesos.peso')}</th><th title="${t('pesos.unidade_dica')}">${t('pesos.unidade')}</th><th>${t('pesos.onde')}</th></tr>`;
  h += Object.entries(P.stats || {}).map(([k, st]) => `<tr><td>${esc(rotuloStat(k, st))}${st.teto ? ` <span class="mut">(${t('pesos.ate', { n: st.teto })})</span>` : ''}${st.apos_nivel ? ` <span class="mut">(${t('pesos.apos', { peso: esc(nomePeso(st.apos_nivel.peso)), n: st.apos_nivel.nivel })})</span>` : ''}</td>`
    + `<td><select data-peso="${k}">${Object.keys(P.niveis || Object.fromEntries(PESOS.map((x) => [x, 1]))).map((n) => `<option value="${n}"${n === st.peso ? ' selected' : ''}>${esc(nomePeso(n))}</option>`).join('')}</select></td>`
    + `<td><input type="number" min="0.1" step="any" data-unidade="${k}" value="${st.unidade}"></td><td class="mut">${esc((st.espacos || ['todos']).map((x) => tOu('espaco.' + x, x)).join(', '))}</td></tr>`).join('');
  h += `</table>${P.nota ? `<p class="mut">${esc(tx(P.nota))}</p>` : ''}<p class="mut">${t('pesos.arma', { armas: esc((P.armas_principais || []).map((x) => tOu('arma.' + x, x)).join(', ') || t('qualquer')) })}</p></div>`;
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

// ---------------------------------------------------------------- etapas do guia (Atos 1-2, 2-3…) e .build
const ETs = () => S.b?.etapas || [];
const faixaE = (v) => (Array.isArray(v) && v.length ? [v[0], v[1] ?? v[0]] : null);
// mesma regra do Rust (etapas.rs): pelo nível quando todas as etapas têm faixa de nível;
// senão pelo ato: a última etapa cujo primeiro ato já chegou (Ato 4 → "Atos 4-5+")
function etapaGuiaIdx() {
  const et = ETs();
  if (!et.length) return -1;
  const porNivel = et.every((e) => faixaE(e.niveis));
  const agora = porNivel ? (nivelPersonagem() || 0) : (S.area?.ato || numAto(S.ato) || 0);
  let i0 = 0;
  et.forEach((e, i) => { const f = faixaE(porNivel ? e.niveis : e.atos); if (f && agora > 0 && f[0] <= agora) i0 = i; });
  return i0;
}
function etapaSel() {
  const et = ETs(), atual = etapaGuiaIdx();
  const i = et.findIndex((e) => e.id === S.etapa);
  return { et, atual, i: i >= 0 ? i : Math.max(0, atual) };
}
const abasEtapas = (et, atual, i) => `<div class="etapas" role="tablist">${et.map((e, k) => `<button role="tab" data-acao="etapa" data-v="${esc(e.id)}" aria-selected="${k === i}" class="${k === atual ? 'atual' : ''}"${k === atual ? ` title="${t('etapa.atual')}"` : ''}>${esc(e.nome)}</button>`).join('')}</div>`;
const semRomano = (n) => String(n).replace(/\s+(I|II|III|IV|V)$/, '');
// o que mudou nas gemas de uma etapa para a seguinte
function mudancas(ant, e) {
  if (!ant || !e) return [];
  const out = [];
  for (const g of e.gemas || []) {
    const a = (ant.gemas || []).find((x) => x.nome === g.nome);
    if (!a) { out.push({ tipo: 'nova', gema: g.nome }); continue; }
    const sa = a.suportes || [], se = g.suportes || [];
    for (const s of se) if (!sa.includes(s)) {
      const de = sa.find((x) => !se.includes(x) && semRomano(x) === semRomano(s));
      out.push(de ? { tipo: 'troca', gema: g.nome, sup: s, de } : { tipo: 'sup+', gema: g.nome, sup: s });
    }
    for (const s of sa) if (!se.includes(s) && !se.some((x) => semRomano(x) === semRomano(s))) out.push({ tipo: 'sup-', gema: g.nome, sup: s });
    if ((a.set || null) !== (g.set || null)) out.push({ tipo: 'set', gema: g.nome, de: a.set, para: g.set });
  }
  for (const a of ant.gemas || []) if (!(e.gemas || []).some((x) => x.nome === a.nome)) out.push({ tipo: 'saiu', gema: a.nome });
  return out;
}
function mudancaHtml(m) {
  const g = `<span class="inl">${ico(m.gema, 'xs')}<b>${esc(nj(m.gema))}</b></span>`;
  const s = (n) => `<span class="inl">${ico(n, 'xs')}${esc(nj(n))}</span>`;
  const set = (n) => (n ? t('set_n', { n }) : t('gemas.dois_sets'));
  const sim = { nova: '+', saiu: '−', 'sup+': '+', 'sup-': '−', troca: '↑', set: '⇄' }[m.tipo];
  const cls = { nova: 'mais', 'sup+': 'mais', troca: 'mais', saiu: 'menos', 'sup-': 'menos', set: '' }[m.tipo];
  const txt = {
    nova: () => t('mud.nova', { g }), saiu: () => t('mud.saiu', { g }),
    'sup+': () => t('mud.sup_mais', { g, s: s(m.sup) }), 'sup-': () => t('mud.sup_menos', { g, s: s(m.sup) }),
    troca: () => t('mud.troca', { g, de: s(m.de), s: s(m.sup) }), set: () => t('mud.set', { g, de: set(m.de), para: set(m.para) }),
  }[m.tipo]();
  return `<span class="mu ${cls}">${sim}</span> ${txt}`;
}
function gemasEtapasHtml() {
  const { et, atual, i } = etapaSel();
  const e = et[i], ant = et[i - 1];
  const g = S.b.gemas || {};
  const nv = nivelPersonagem() || 0;
  let h = `<div class="painel ouro"><div class="tit">${t('gemas.plano')}</div>${abasEtapas(et, atual, i)}`;
  const at = e.atributos_suporte;
  if (at) h += `<div class="attr-sup">${t('gemas.attr_suporte')}: ${[['dex', 'attr.des'], ['str', 'attr.for'], ['int', 'attr.int']].filter(([k]) => at[k] != null).map(([k, n]) => `<span class="badge">${t(n)} ${at[k]}</span>`).join('')}</div>`;
  h += '<div class="cartoes">' + (e.gemas || []).map((x, n) => {
    const a = ant ? (ant.gemas || []).find((y) => y.nome === x.nome) : null;
    const nova = ant && !a;
    const sups = x.suportes || [];
    return `<div class="cartao${nova ? ' novo' : ''}" id="k-et-${i}-${n}"><div class="c-top">${ico(x.nome, 'g')}<div class="c-nm"><b>${njHtml(x.nome)}</b><div>`
      // .build não traz o set: sem a chave "set" não mostra nada (null = o guia diz que vale nos dois)
      + (x.set ? `<span class="badge ouro">${t('set_n', { n: x.set })}</span>` : 'set' in x ? `<span class="badge" title="${t('gemas.dois_sets_dica')}">${t('gemas.dois_sets')}</span>` : '')
      + (x.nivel > 1 ? `<span class="badge${x.nivel > nv ? ' bloq' : ''}">${t('nivel_n', { n: x.nivel })}</span>` : '')
      + (nova ? `<span class="badge novo">${t('gemas.novo')}</span>` : '') + '</div></div></div>'
      + `<div class="c-sups">${sups.length ? sups.map((s) => {
        const ns = a && !(a.suportes || []).includes(s);
        const sn = x.suportes_nivel?.[s];
        return `<div class="c-sup${ns ? ' novo' : ''}">${ico(s, 's')}<span>${njHtml(s)}</span>${sn ? ` <span class="mut">(${t('nivel_n', { n: sn })})</span>` : ''}${ns ? `<span class="badge novo">${t('gemas.novo')}</span>` : ''}</div>`;
      }).join('') : `<div class="mut">${t('gema.sem_suportes')}</div>`}</div></div>`;
  }).join('') + '</div>';
  h += `<div class="tit" style="font-size:14px;margin-top:12px">${ant ? t('gemas.mudou', { etapa: esc(ant.nome) }) : t('gemas.mudou_tit')}</div>`;
  const ms = mudancas(ant, e);
  h += ant ? (ms.length ? `<ul class="mud">${ms.map((m) => `<li>${mudancaHtml(m)}</li>`).join('')}</ul>` : `<div class="mut">${t('gemas.mesmas')}</div>`) : `<div class="mut">${t('gemas.primeira')}</div>`;
  if (g.nota_habilidades) h += `<p class="mut">${fmt(g.nota_habilidades)}</p>`;
  if (S.b.fonte_etapas) h += `<p class="mut">${fmt(S.b.fonte_etapas)}</p>`;
  h += '</div>';
  // build importada de .build: sem roteiro dos atos nem gemas de espírito, não há o que mostrar ao lado
  if (!(S.b.atos || []).length && !(g.espirito || []).length) return h;
  return `<div class="grade g-2" style="margin-top:0"><div>${h}</div><div>${espiritoLateral()}</div></div>`;
}
// aviso no overlay e na tela Agora quando a etapa do guia muda (pelo ato ou nível)
function verificarEtapa(silencioso) {
  const i = etapaGuiaIdx();
  if (i < 0) { S.etapaVista = null; return; }
  const ant = S.etapaVista;
  S.etapaVista = i;
  if (ant != null && ant !== i) S.etapa = null; // a aba escolhida à mão volta para a etapa atual
  if (silencioso || ant == null || ant === i) return;
  const et = ETs();
  S.avisoEtapa = { i, de: ant, n: mudancas(et[i - 1], et[i]).length };
}
function avisoEtapaHtml() {
  const a = S.avisoEtapa;
  // o aviso de nível ("Nível X: entra …") tem prioridade: enquanto houver um, este espera
  if (!a || S.avisosNivel.some((x) => (x.entra || []).length)) return '';
  const e = ETs()[a.i];
  if (!e) return '';
  return `<div class="card aviso-nivel etapa" data-acao="ok-etapa" title="${t('clique_dispensar')}">◆ <b>${t('etapa.aviso', { etapa: esc(e.nome) })}</b>`
    + `${a.n ? ` <span class="mut">— ${t('etapa.aviso_mud', { n: a.n })}</span>` : ''}</div>`;
}
// "Nível X: entra [gema/item]": níveis do .build (level_interval) na etapa atual
function entraNoNivel(de, ate) {
  const e = ETs()[etapaGuiaIdx()];
  if (!e) return [];
  const out = [];
  const dentro = (n) => n > 1 && n >= de && n <= ate;
  for (const g of e.gemas || []) {
    if (dentro(g.nivel)) out.push(g.nome);
    for (const [s, n] of Object.entries(g.suportes_nivel || {})) if (dentro(n)) out.push(s);
  }
  for (const [, it] of Object.entries(e.equipamento || {})) {
    for (const x of it && (it.set1 || it.set2) ? [it.set1, it.set2] : [it]) if (x?.nome && dentro(x.nivel)) out.push(x.nome);
  }
  return [...new Set(out)];
}

// ---------------------------------------------------------------- boneco com os itens sugeridos da etapa
const ESP_ETAPA = { arma: ['mainHand', 1], elmo: ['helmet'], amuleto: ['amulet'], mao2: ['offHand', 1], anel1: ['leftRing'], corpo: ['body'], anel2: ['rightRing'], luvas: ['gloves'], cinto: ['belt'], botas: ['boots'] };
const ICO_BASE = { dagger: 'Dagger', amulet: 'Amulet', belt: 'Belt', 'body-armour': 'Body Armour', boots: 'Boots', gloves: 'Gloves', helmet: 'Helmet', ring: 'Ring', lifeflask: 'Life Flask', manaflask: 'Mana Flask', utilityflask: 'Sapphire Charm' };
const ICO_ESP = { mainHand: 'Dagger', offHand: 'Dagger', helmet: 'Helmet', amulet: 'Amulet', leftRing: 'Ring', rightRing: 'Ring', body: 'Body Armour', gloves: 'Gloves', belt: 'Belt', boots: 'Boots', flask1: 'Life Flask', flask2: 'Mana Flask', charm1: 'Sapphire Charm', charm2: 'Topaz Charm', charm3: 'Ruby Charm' };
function itemEtapa(e, k, set) {
  const v = (e.equipamento || {})[k];
  if (!v) return null;
  return v.set1 || v.set2 ? v['set' + (set || 1)] || null : v;
}
function prioridadeDe(e, k, set) {
  const p = (e.prioridade_equipamento || []).find((x) => x.espaco === k && (x.set == null || x.set === (set || 1)));
  return p ? p.ordem : null;
}
const nomeEspacoEt = (k, set) => `${tOu('esp_et.' + k, k)}${set ? ' · ' + t('set_n', { n: set }) : ''}`;
function slotSugerido(e, k, set, pos, pe) {
  const it = itemEtapa(e, k, set);
  const pr = prioridadeDe(e, k, set);
  const icone = ico(it?.nome && temNome(it.nome) && S.b.icones?.[it.nome] ? it.nome : ICO_BASE[it?.base] || ICO_ESP[k], 'm');
  const nv = nivelPersonagem() || 0;
  let d = `<div class="dica-slot"><div class="t">${esc(nomeEspacoEt(k, set))}</div>`;
  d += it?.nome ? `<div><b>${esc(nj(it.nome))}</b>${it.base ? ` <span class="mut">· ${esc(tOu('base.' + it.base, it.base))}</span>` : ''}${it.unico ? ` <span class="badge ouro">${t('equip.unico')}</span>` : ''}</div>` : `<div class="mut">${t('equip.sem_item')}</div>`;
  if (pr) d += `<div>${t('equip.prioridade', { n: pr })}</div>`;
  if (it?.nivel > 1) d += `<div class="${it.nivel > nv ? 'mut' : ''}">${t('equip.entra_nivel', { n: it.nivel })}</div>`;
  const mods = it?.mods || [];
  d += `<div class="k">${t('equip.afixos')}</div>` + (mods.length ? `<ul class="afx">${mods.map((m) => `<li>${esc(m)}</li>`).join('')}</ul>` : `<div class="mut">${t('equip.sem_afixos')}</div>`);
  if ((it?.notas || []).length) d += `<div class="k">${t('equip.notas')}</div>${it.notas.map((n) => `<div class="mut">${esc(n)}</div>`).join('')}`;
  d += '</div>';
  const estilo = pos ? ` style="grid-column:${pos[0]} / span ${pos[2]};grid-row:${pos[1]} / span ${pos[3]}"` : '';
  const curto = it?.nome ? esc(nj(it.nome)) : '—';
  return `<div class="slot sug${it?.nome ? '' : ' vazio'}" tabindex="0"${estilo} aria-label="${esc(nomeEspacoEt(k, set))}">${icone}`
    + (pr ? `<span class="pr" title="${t('equip.prioridade', { n: pr })}">${pr}</span>` : '')
    + `<span class="nm-it">${curto}</span>${d}</div>`;
}
function bonecoSugeridoHtml() {
  const { et, atual, i } = etapaSel();
  const e = et[i];
  if (!e) return '';
  let h = `<div class="painel ouro"><div class="tit">${t('equip.sugerido')}</div>${abasEtapas(et, atual, i)}<div class="boneco sugerido">`;
  for (const [id, [k, set]] of Object.entries(ESP_ETAPA)) h += slotSugerido(e, k, set, POS_SLOT[id]);
  h += '</div><div class="boneco-pe sugerido">';
  h += [['mainHand', 2], ['offHand', 2]].map(([k, s]) => slotSugerido(e, k, s, null, true)).join('') + '<span class="sep"></span>';
  h += ['flask1', 'flask2'].map((k) => slotSugerido(e, k, null, null, true)).join('') + '<span class="sep"></span>';
  h += ['charm1', 'charm2', 'charm3'].map((k) => slotSugerido(e, k, null, null, true)).join('');
  h += `</div><p class="mut" style="text-align:center">${t('equip.sugerido_rodape')}</p>`;
  const pe = S.itens?.pesos;
  if (DESK && pe?.etapa === e.id) {
    const novos = Object.entries(pe.stats || {}).filter(([, s]) => s.da_etapa || (s.espacos_etapa || []).length);
    if (novos.length) h += `<p class="mut">${t('equip.pesos_etapa')} ${novos.map(([k, s]) => `<span class="badge ouro">${esc(rotuloStat(k, s))} · ${esc((s.espacos_etapa || s.espacos || []).map((x) => tOu('espaco.' + x, x)).join(', '))}</span>`).join(' ')}</p>`;
  }
  return h + '</div>';
}

// ---------------------------------------------------------------- árvore e ascendência por etapa
function arvoreEtapasHtml() {
  const { et, atual, i } = etapaSel();
  const e = et[i], ant = et[i - 1];
  const antes = new Set(ant?.notaveis_arvore_em_ordem || []);
  const nots = e.notaveis_arvore_em_ordem || [];
  let h = `<div class="painel ouro"><div class="tit">${t('arv.ordem')}</div>${abasEtapas(et, atual, i)}`;
  h += nots.length ? '<ol class="nots">' + nots.map((n, k) => {
    const novo = ant && !antes.has(n);
    return `<li class="${novo ? 'novo' : ''}" id="k-not-${i}-${k}">${ico(n, 'n')}<span>${njHtml(n)}</span>${novo ? `<span class="badge novo">${t('arv.novo')}</span>` : ''}</li>`;
  }).join('') + '</ol>' : `<div class="mut">${t('arv.sem_notaveis')}</div>`;
  const np = e.passivas_n ?? (e.passivas_ids_jogo || []).length;
  if (np) h += `<p class="mut">${t('arv.passivas', { n: np, m: nots.length })}</p>`;
  return h + '</div>';
}
function ascEtapasHtml() {
  const et = ETs();
  const ordem = [];
  et.forEach((e) => (e.ascendencia_em_ordem || []).forEach((n) => { if (!ordem.some((o) => o.n === n)) ordem.push({ n, e }); }));
  if (!ordem.length) return '';
  return `<div class="painel" style="margin-top:14px"><div class="tit">${t('asc.ordem_arquivo')}</div>`
    + ordem.map((o, k) => `<div class="faca"><span class="badge ouro" style="margin:0">${k + 1}</span>${ico(o.n, 'n')}<div><div class="v"><b>${njHtml(o.n)}</b></div><div class="k">${t('asc.desde', { etapa: esc(o.e.nome) })}</div></div></div>`).join('')
    + '</div>';
}

// ---------------------------------------------------------------- Gemas por etapa
function etapaAtual() {
  const nv = nivelPersonagem() || 0;
  const et = S.b.gemas?.etapas || [];
  const n = et.find((e) => e.nivel && nv >= e.nivel && !e.todas);
  if (n) return n.id;
  const a = numAto(S.ato);
  return (et.find((e) => (e.atos || []).includes(a)) || et[0] || {}).id;
}
function linhasEtapa(e) {
  const g = S.b.gemas || {};
  const et = g.etapas || [];
  if (e.igual_a) e = { ...(et.find((x) => x.id === e.igual_a) || {}), ...e, habilidades: (et.find((x) => x.id === e.igual_a) || {}).habilidades };
  if (e.todas) return (g.habilidades || []).map((h) => ({ nome: h.nome, quando: t('libera_nivel', { n: (g.niveis || {})[h.nome] ?? '?' }) }));
  return e.habilidades || [];
}
R.gemas = () => {
  if (ETs().length) return gemasEtapasHtml();
  const g = S.b.gemas || {};
  const et = g.etapas || [];
  const atual = etapaAtual();
  const sel = et.find((e) => e.id === (S.etapa || atual)) || et[0];
  const ia = et.findIndex((e) => e.id === atual), is = et.indexOf(sel);
  const pegas = prog().gemas_pegas || [];
  const tit = (e) => esc(tOu('etapa.' + e.id, e.titulo));
  let h = `<div class="painel ouro"><div class="tit">${t('gemas.plano')}</div>`;
  h += `<div class="etapas" role="tablist">${et.map((e) => `<button role="tab" data-acao="etapa" data-v="${e.id}" aria-selected="${e === sel}" class="${e.id === atual ? 'atual' : ''}">${tit(e)}</button>`).join('')}</div>`;
  const linhas = sel ? linhasEtapa(sel) : [];
  const abertas = gemasAbertas();
  if (linhas.length) {
    h += `<table class="tg"><tr><th>#</th><th>${t('gemas.gema')}</th><th>${t('gemas.suportes')}</th><th>${t('gemas.set')}</th><th>${t('gemas.quando')}</th></tr>`;
    h += linhas.map((l, i) => {
      const hb = (g.habilidades || []).find((x) => x.nome === l.nome) || { nome: l.nome, suportes: [] };
      const sups = hb.suportes || [];
      const ok = is < ia || pegas.includes(l.nome);
      const ab = abertas.includes(l.nome);
      const nv = nivelPersonagem() || 0;
      return `<tr><td class="n">${i + 1}</td><td><div class="gm">${ico(l.nome, 'm')}<span>${njHtml(l.nome)}</span><button class="mini" data-acao="gema-det" data-g="${esc(l.nome)}" aria-expanded="${ab}" title="${t('detalhes.ver')}">${ab ? '▾' : '▸'}</button></div></td>`
        + `<td><div class="sps">${sups.length ? sups.map((s) => /^\(/.test(s) ? `<span class="mut">— ${t('vazio')}</span>` : `<span class="inl${((g.niveis || {})[s] || 0) > nv ? ' bloq' : ''}">${ico(s, 'xs')}${njHtml(s)}</span>`).join('') : NAO()}</div></td>`
        + `<td>${hb.set ? `<span class="badge ouro">${esc(hb.set)}</span>` : NAO()}</td>`
        + `<td class="q${ok ? ' ok' : ''}">${fmt(l.quando || '')}${ok ? ' ✓' : ''}</td></tr>`
        + (ab ? `<tr><td></td><td colspan="4">${gemaDetalhe(hb)}</td></tr>` : '');
    }).join('') + '</table>';
  } else h += `<div class="card pend">${sel?.nota ? fmt(sel.nota) : t('nao_informado')}</div>`;
  if (linhas.length && sel?.nota) h += `<p class="mut">${fmt(sel.nota)}</p>`;
  if (g.nota_habilidades) h += `<p class="mut">${fmt(g.nota_habilidades)}</p>`;
  // próxima mudança: a primeira etapa com conteúdo depois da atual
  const novas = (e) => linhasEtapa(e).filter((l) => !linhasEtapa(et[ia] || {}).some((x) => x.nome === l.nome));
  const prox = et.slice(ia + 1).find((e) => novas(e).length);
  if (prox) {
    const ns = novas(prox);
    h += `<div class="rodape-g"><span class="i">ⓘ</span><span><b class="ouro-t">${t('gemas.proxima')}</b> ${tit(prox)} — ${ns.length ? ns.map((l) => `<span class="inl">${ico(l.nome, 'xs')}${esc(nj(l.nome))}</span>${l.quando ? ` <span class="mut">(${fmt(l.quando)})</span>` : ''}`).join(', ') : t('gemas.mesmas')}</span></div>`;
  }
  h += '</div>';
  return `<div class="grade g-2" style="margin-top:0"><div>${h}</div><div>${espiritoLateral()}</div></div>`;
};
function espiritoLateral() {
  const g = S.b.gemas || {};
  const esp = S.rec?.espirito;
  let lat = `<div class="painel ouro"><div class="tit">${t('espirito')}</div>${esp ? barra(`${ico('Uncut Spirit Gem', 'xs')} ${t('espirito.missoes')}`, esp.obtido, esp.total, 'azul') : SO_PC()}`;
  lat += (g.espirito || []).map((e) => {
    const cabe = esp && e.custo <= esp.obtido;
    return `<div class="faca">${ico(e.nome, 'm')}<div><div class="v"><b>${njHtml(e.nome)}</b> <span class="badge">${t('espirito.custo', { n: e.custo || '?' })}</span></div>`
      + `<div class="k">${esp ? (cabe ? `<span class="ok-t">${t('espirito.cabe')}</span>` : `${t('espirito.cabe_com', { n: e.custo })} <span class="mut">(${t('espirito.tem', { n: esp.obtido })})</span>`) : ''} · ${fmt(e.texto || '')}</div></div></div>`;
  }).join('');
  lat += '</div>';
  return lat;
}
// ---------------------------------------------------------------- Ascendência
R.asc = () => {
  const a = S.b.ascendencia || {};
  const ob = S.rec?.asc?.obtido || 0;
  let esq = `<div class="painel ouro"><div class="tit">${t('aba.asc')}${S.b.classe_ascendencia ? ` · ${t('asc.trilha')}: ${esc(nj(S.b.classe_ascendencia))}` : ''}</div>`;
  esq += (a.ordem || []).map((o, i) => {
    const ate = Number(String(o.pontos).split(/\D+/).filter(Boolean).pop()) || 0;
    const ganho = S.rec && ate <= ob;
    return `<div class="asc-ord${ganho ? ' ganho' : ''}" id="k-asc-${i}"><div class="pts">${ganho ? '✓ ' : ''}${t('asc.pontos', { p: esc(o.pontos) })}</div><div class="nos">${(o.nos || []).map((n) => ico(n, 'n')).join('')}</div>`
      + `<div><b>${(o.nos || []).map((n) => esc(nj(n))).join(' → ')}</b>${o.fixo ? `<span class="badge ouro">${t('asc.fixo')}</span>` : ''}<div class="mut">${fmt(o.texto || '')}</div></div></div>`;
  }).join('');
  if (a.alerta) esq += `<div class="al" style="margin-top:8px"><span class="ic-a">⚠</span><span class="tx">${fmt(a.alerta)}</span></div>`;
  esq += '</div>';
  esq += ascEtapasHtml();
  if ((a.defesas || []).length) esq += `<div class="painel" style="margin-top:14px"><div class="tit">${t('asc.defesas')}</div>${lista(a.defesas, 'def')}</div>`;
  let dir = `<div class="painel ouro"><div class="tit">${t('asc.pontos_tit')}</div>`;
  if (S.rec) {
    dir += `<div class="pts-grande">${ob} <span class="mut" style="font-size:16px">${t('asc.de_campanha', { n: S.rec.asc.total })}</span></div>`;
    dir += S.rec.asc.itens.map((x) => `<div class="pt-l"><span class="${x.feito ? 'ok-t' : 'mut'}">${x.feito ? '✓' : '○'}</span><span>${fmt(tx(x.texto).split(':').slice(1).join(':').trim() || tx(x.texto))} <span class="mut">(${t('ato', { n: x.ato })}, +${x.valor})</span></span></div>`).join('');
    dir += `<div class="pt-l"><span class="mut">○</span><span>${t('asc.resto')}</span></div>`;
    const pa = proximoAsc();
    if (pa) dir += `<div class="tit" style="margin-top:12px">${t('asc.proximos')}</div><div class="faca">${pa.nos.map((n) => ico(n, 'm')).join('')}<div><div class="v"><b>${pa.nos.map((n) => esc(nj(n))).join(' / ')}</b></div><div class="k">${t('asc.pontos', { p: esc(pa.pontos) })} · ${esc(pa.onde)}</div></div></div>`;
    dir += `<p class="mut">${t('asc.marque_trials')}</p>`;
  } else dir += SO_PC();
  dir += '</div>';
  return `<div class="grade g-2" style="margin-top:0"><div>${esq}</div><div>${dir}</div></div>`;
};
// ---------------------------------------------------------------- Árvore (sem desenho falso)
R.arvore = () => {
  const a = S.b.arvore || {};
  let esq = ETs().length ? arvoreEtapasHtml() + '<div class="painel" style="margin-top:14px">' : `<div class="painel ouro"><div class="tit">${t('arv.titulo')}</div>`;
  if (!ETs().length) esq += `<div class="tit" style="font-size:14px">${t('arv.nos')}</div>`;
  if (ETs().length) esq += `<div class="tit">${t('arv.titulo')}</div>`;
  else esq += (a.notaveis || []).length ? a.notaveis.map((n) => `<div class="lin">${ico(typeof n === 'string' ? n : n.nome, 'n')}<span>${fmt(typeof n === 'string' ? n : `**${n.nome}** ${n.texto || ''}`)}</span></div>`).join('')
    : `<div class="card pend">${t('nao_informado')}${a.pendente ? ` <span class="mut">— ${esc(a.pendente)}</span>` : ''}</div>`;
  if (a.pontos) esq += `<p>${fmt(a.pontos)}</p>`;
  esq += '</div>';
  let dir = `<div class="painel"><div class="tit">${t('arv.dicas')}</div>${(a.dicas || []).length ? lista(a.dicas, 'arv') : NAO()}</div>`;
  dir += `<div class="painel" style="margin-top:14px"><div class="tit">${t('arv.pob')}</div>`
    + `<textarea class="pob" disabled placeholder="${t('arv.pob_ph')}"></textarea>`
    + `<p class="mut">${t('arv.pob_nota')}</p></div>`;
  return `<div class="grade g-2" style="margin-top:0"><div>${esq}</div><div>${dir}</div></div>`;
};
// ---------------------------------------------------------------- Equipamento
// boneco no layout do inventário: [coluna, linha, largura, altura]
const POS_SLOT = { arma: [1, 1, 1, 3], elmo: [3, 1, 1, 1], amuleto: [4, 1, 1, 1], mao2: [5, 1, 1, 3], anel1: [2, 2, 1, 1], corpo: [3, 2, 1, 2], anel2: [4, 2, 1, 1], luvas: [2, 4, 1, 1], cinto: [3, 4, 1, 1], botas: [4, 4, 1, 1], set2: [1, 4, 1, 1] };
function dicaSlot(l) {
  const it = l.item;
  return `<div class="dica-slot"><div class="t">${esc(l.nome)}</div>`
    + (l.comparavel ? `<div>${t('slot.usa')} ${it ? `<b>${esc(it.nome || it.base)}</b> (${t('slot.nota', { n: numero(l.nota) })})` : `<span class="mut">${t('slot.nada')}</span>`}</div>`
      + `<div>${t('slot.procure')} ${l.procure.length ? l.procure.map(esc).join(', ') : NAO()}</div><div>${t('slot.base')} ${NAO()}</div>` : `<div class="mut">${t('slot.nao_compara')}</div>`)
    + (l.dicas || []).map((d) => `<div class="mut">• ${fmt(tx(d))}</div>`).join('') + '</div>';
}
const numero = (n) => (uiEn() ? String(n) : String(n).replace('.', ','));
function bonecoHtml(mini) {
  const v = S.inv;
  if (!v) return SO_PC();
  const notas = v.linhas.filter((l) => l.nota != null).map((l) => l.nota);
  const max = Math.max(1, ...notas);
  const cls = (l) => (l.fraco ? 'ruim' : l.item ? (l.nota >= max * 0.6 ? 'bom' : 'med') : l.comparavel ? 'vazio' : 'extra');
  let h = `<div class="boneco${mini ? ' mini' : ''}">`;
  for (const l of v.linhas) {
    const pos = POS_SLOT[l.id];
    if (!pos) continue;
    const icone = l.id === 'set2' ? `${ico('Dagger', 'xs')}${ico('Talisman', 'xs')}` : ico(l.icone, 'm');
    h += `<div class="slot ${cls(l)}" tabindex="0" style="grid-column:${pos[0]} / span ${pos[2]};grid-row:${pos[1]} / span ${pos[3]}" aria-label="${esc(l.nome)}"${mini ? ` title="${esc(l.nome)}"` : ''}>${icone}`
      + `<span class="nt">${l.nota != null ? numero(l.nota) : l.id === 'set2' ? 'Set II' : '—'}</span>${mini ? '' : dicaSlot(l)}</div>`;
  }
  h += '</div>';
  if (!mini) {
    const fr = v.linhas.find((l) => l.id === 'frascos'), ch = v.linhas.find((l) => l.id === 'charms');
    h += '<div class="boneco-pe">'
      + ['Life Flask', 'Mana Flask'].map((n) => `<div class="slot extra" tabindex="0">${ico(n, 'm')}${dicaSlot({ ...fr, nome: t(n === 'Life Flask' ? 'slot.frasco_vida' : 'slot.frasco_mana') })}</div>`).join('')
      + '<span class="sep"></span>'
      + [0, 1, 2, 3, 4, 5].map((i) => { const n = ['Sapphire Charm', 'Topaz Charm', 'Ruby Charm'][i]; return `<div class="slot ${n ? 'extra' : 'vazio'}" tabindex="0">${n ? ico(n, 'm') : ''}${dicaSlot({ ...ch, nome: n ? nj(n) : t('slot.charm_extra') })}</div>`; }).join('')
      + `</div><p class="mut" style="text-align:center">${t('slot.rodape')}</p>`;
  }
  return h;
}
function resistHtml() {
  const v = S.inv;
  if (!v) return SO_PC();
  return `<div class="tit" style="font-size:14px;margin-top:0">${t('resistencias')}</div>` + v.resistencias.filter((r) => r.chave !== 'res_caos').map((r) => {
    const pc = Math.min(100, Math.round((r.valor / r.teto) * 100));
    return `<div class="barra-r"><div class="l"><span>${esc(t('res.' + r.chave))}</span><span class="${r.abaixo ? 'rd-t' : 'ok-t'}">${Math.round(r.valor)}% / ${r.teto}%</span></div><div class="trilho"><i style="width:${pc}%;${r.abaixo ? 'background:linear-gradient(#ff8a7a,#a3271b)' : ''}"></i></div></div>`;
  }).join('') + `<div class="mut">${t('resist.fonte')}</div>`;
}
function melhoriasHtml() {
  const m = S.inv?.melhorias || [];
  return `<div class="tit" style="font-size:14px">${t('melhorias')}</div>` + (m.length ? m.map((x, i) => `<div class="faca"><span class="badge ouro" style="margin:0">${i + 1}</span>${ico(x.icone, 'xs')}<div><div class="v">${esc(x.nome)} <span class="mut">(${esc(x.motivo)})</span></div>${x.procure?.length ? `<div class="k">${t('procure')}: ${x.procure.map(esc).join(', ')}</div>` : ''}</div></div>`).join('') : `<div class="mut">${t('melhorias.nada')}</div>`);
}
R.equip = () => {
  const e = S.b.equipamento || {};
  let esq = `<div class="painel ouro"><div class="tit">${t('aba.equip')}</div>${bonecoHtml(false)}</div>`;
  let dir = `<div class="painel ouro">${resistHtml()}${melhoriasHtml()}`;
  const u = S.itens?.ultimo;
  dir += `<div class="tit" style="font-size:14px">${t('ultimo_item')}</div>${u ? `<div class="faca"><span class="badge">${esc(u.resultado.simbolo)}</span><div><div class="v">${esc(u.item.nome)}</div><div class="k">${esc(u.resultado.titulo)}</div></div></div>` : `<div class="mut">${t('ultimo_item.nenhum')}</div>`}</div>`;
  let h = ETs().length ? `<div style="margin-bottom:14px">${bonecoSugeridoHtml()}</div>` : '';
  h += `<div class="grade g-2" style="margin-top:0"><div>${esq}</div><div>${dir}</div></div>`;
  h += `<h2>${t('equip.atributos')}</h2><div class="grade g-3" style="margin-top:0">`;
  h += (e.grupos || []).map((g, gi) => `<div class="painel"><div class="tit">${fmt(g.titulo)}</div>${(g.itens || []).map((it, i) => `<div class="lin" id="k-eq-${gi}-${i}">`
    + `<span class="ics">${(it.icones || []).map((n) => ico(n, 'm')).join('')}</span><span>${fmt(it.texto)}</span></div>`).join('')}</div>`).join('');
  h += '</div>';
  if (e.nota) h += `<p class="mut">${fmt(e.nota)}</p>`;
  if (DESK) h += itensHtml();
  return h;
};
// ---------------------------------------------------------------- Rotação
R.rot = () => {
  const r = S.b.rotacao || {};
  let h = '<div class="grade g-3" style="margin-top:0">';
  h += (r.combos || []).map((c, i) => `<div class="painel ouro" id="k-rc-${i}"><div class="tit">${fmt(c.titulo)}</div>`
    + `<div class="flow">${c.passos.map((p, j) => `<span class="par">${j ? '<i>→</i>' : ''}<span class="passo"><span class="badge ouro" style="margin:0 2px">${j + 1}</span>${ico(p, 'm')}${esc(nj(p))}</span></span>`).join('')}</div>`
    + `${c.nota ? `<p class="mut">${fmt(c.nota)}</p>` : ''}</div>`).join('');
  h += '</div>';
  if ((r.mecanica || []).length) h += `<div class="painel" style="margin-top:14px"><div class="tit">${t('rot.ciclo')}</div><ol class="ciclo">${r.mecanica.map((x, i) => `<li id="k-rm-${i}"><span>${fmt(x)}</span></li>`).join('')}</ol></div>`;
  if (r.alerta) h += `<div class="painel alertas" style="margin-top:14px"><div class="al"><span class="ic-a">⚠</span><span class="tx">${fmt(r.alerta)}</span></div></div>`;
  return h;
};
R.novas = () => {
  const n = S.b.novidades || {};
  let h = (n.secoes || []).map((s, si) => `<h2>${fmt(s.titulo)}</h2><div class="card">${lista(s.itens, 'nv-' + si)}</div>`).join('');
  if (n.fontes) h += `<p class="mut">${fmt(n.fontes)}</p>`;
  return h;
};
R.ajustes = () => {
  const c = S.est.config;
  // idioma: vale na hora, também para o overlay e a seta de itens
  const MODOS = ['pt', 'en', 'misto', 'misto_trad'];
  let h = `<h2>${t('aj.idioma')}</h2><div class="card">`;
  h += MODOS.map((m) => `<label class="ck"><input type="radio" name="idioma" data-idioma="${m}"${modoIdioma() === m ? ' checked' : ''}><span><b>${t('idioma.' + m)}</b> <span class="mut">— ${t('idioma.' + m + '.ex')}</span></span></label>`).join('');
  h += `<p class="mut">${t('idioma.nota')}</p></div>`;
  h += `<h2>${t('aj.deteccao')}</h2><div class="card">`;
  h += `<div>${t('aj.arquivo')} ${c.client_txt ? `<code>${esc(c.client_txt)}</code>` : `<span class="mut">${t('nenhum')}</span>`}</div>`;
  h += logInfoHtml();
  h += `<div class="campo"><button class="pri" data-acao="escolher-log">${t('escolher_client')}…</button>`;
  if (c.client_txt) h += `<button data-acao="desligar-log">${t('aj.desligar')}</button>`;
  h += '</div>';
  const sug = (S.est.sugestoes_log || []).filter((s) => s !== c.client_txt);
  if (sug.length) h += `<div class="mut">${t('aj.encontrado')}</div>${sug.map((s) => `<div class="campo"><code>${esc(s)}</code><button data-acao="usar-log" data-v="${esc(s)}">${t('usar')}</button></div>`).join('')}`;
  h += `<p class="mut">${t('aj.log_nota')}</p></div>`;

  h += personagensHtml();
  h += `<h2>Overlay</h2><div class="card">`;
  h += `<label class="ck">${chk('ov-transp', transpPedido())}<span><b>${t('aj.transparente')}</b> <span class="mut">— ${t('aj.transparente.nota')}</span></span></label>`;
  if (transpPedido() !== transpAtivo()) h += `<div class="aviso-cal" id="aviso-reiniciar">${t('aj.reinicie')} <button class="pri mini" data-acao="reiniciar">${t('aj.reiniciar_agora')}</button></div>`;
  const tr = transpAtivo();
  h += `<div class="campo">${t('aj.fundo')} <input type="range" id="ov-fundo" min="0" max="100" step="5" value="${tr ? fundoOv() : 100}"${tr ? '' : ' disabled'}> <span id="ov-fundo-v">${tr ? fundoOv() : 100}%</span> <span class="mut">${t(tr ? 'aj.fundo.nota' : 'aj.fundo.desligado')}</span></div>`;
  h += `<div class="campo">${t('aj.texto')} <input type="range" id="ov-texto" min="60" max="100" step="5" value="${textoOv()}"> <span id="ov-texto-v">${textoOv()}%</span></div>`;
  h += `<label class="ck">${chk('ov-mouse', c.ov_fundo_mouse !== false)}<span>${t('aj.fundo_mouse')}</span></label>`;
  h += `<p class="mut">${t('aj.contorno')}</p>`;
  h += `<div class="campo"><button class="pri" data-acao="overlay">${t('aj.abrir_overlay')}</button></div>`;
  h += `<p class="mut">${t('aj.atalhos_overlay', { mostrar: `<code>${esc(c.atalho_mostrar)}</code>`, modo: `<code>${esc(c.atalho_modo)}</code>` })}</p></div>`;

  const numc = (k, v, extra = '') => `<input type="number" class="num" data-cfg="${k}" value="${v ?? ''}" ${extra}>`;
  h += `<h2 id="atalhos">${t('at.titulo')}</h2><div class="card">${atalhosHtml(true)}<p class="mut">${t('at.nota')}</p></div>`;
  h += abasAutoHtml();
  h += `<h2>${t('aj.modo_jogo')}</h2><div class="card">`;
  h += `<label class="ck">${chk('cfg-modo-jogo', c.modo_jogo)}<span>${t('aj.modo_jogo.ligado')}</span></label>`;
  h += `<label class="ck">${chk('cfg-paineis-pausa', c.paineis?.pausar_modo_jogo)}<span>${t('aj.modo_jogo.pausar_abas')}</span></label></div>`;
  h += `<h2>${t('aj.itens')}</h2><div class="card">`;
  h += `<label class="ck">${chk('cfg-itens', c.itens_ativo)}<span>${t('aj.itens.seta')}</span></label>`;
  h += `<div class="campo">${t('aj.itens.limite')} ${numc('limite_pct', c.limite_pct, 'min="1" max="100"')} % · ${t('aj.itens.duracao')} ${numc('seta_seg', c.seta_seg, 'min="1" max="30"')} s</div>`;
  const at = c.atributos || {};
  h += `<div class="campo">${t('aj.nivel')} ${numc('nivel_manual', c.nivel_manual, `min="1" max="100" placeholder="${t('aj.nivel.ph')}"`)} <span class="mut">(${t('aj.nivel.nota', { n: esc(S.sessao?.nivel ?? '?') })})</span></div>`;
  h += `<div class="campo">${t('aj.atributos')} ${t('attr.for')} <input type="number" class="num" data-attr="for" value="${at.for ?? ''}"> ${t('attr.des')} <input type="number" class="num" data-attr="des" value="${at.des ?? ''}"> ${t('attr.int')} <input type="number" class="num" data-attr="int" value="${at.int ?? ''}"> <span class="mut">(${t('aj.atributos.nota')})</span></div>`;
  const re = c.res_extra || {};
  h += `<div class="campo">${t('aj.res_extra')} ${['res_fogo', 'res_frio', 'res_raio', 'res_caos'].map((k) => `${t('res.' + k)} ${numc('res_extra.' + k, re[k])}`).join(' ')}</div>`;
  h += `<p class="mut">${t('aj.atalhos_itens', { equipar: `<code>${esc(c.atalho_equipar)}</code>`, fixar: `<code>${esc(c.atalho_fixar)}</code>`, fechar: `<code>${esc(c.atalho_fechar)}</code>` })}</p></div>`;
  h += `<h2>${t('aj.ocr')}</h2><div class="card">`;
  h += `<p>${t('aj.ocr.texto', { tecla: `<code>${esc(c.atalho_ler_tela)}</code>` })}</p>`;
  h += `<div class="campo"><button data-acao="ler-tela"${c.modo_jogo ? ' disabled' : ''}>${t('aj.ocr.ler')}</button></div></div>`;
  h += codigosHtml();
  h += `<h2>${t('aj.api')}</h2><div class="card mut">${t('aj.api.texto')}</div>`;

  h += `<h2>Builds</h2><div class="card">`;
  h += `<p>${t('aj.builds.texto')}</p><div class="campo"><code>${esc(S.est.pasta_dados)}\\builds</code></div>`;
  h += `<div class="campo"><button class="pri" data-acao="importar-build">${t('aj.builds.importar')}</button><button data-acao="pasta-builds">${t('aj.builds.pasta')}</button><button data-acao="recarregar">${t('aj.builds.recarregar')}</button></div>`;
  h += `<p class="mut">${t('aj.builds.importar_nota')}</p>`;
  const im = S.importacao;
  if (im) h += `<div class="card${(im.erros || []).length ? ' alerta' : ''}" id="importacao">${(im.builds || []).map((b) => `<div>✓ <b>${esc(b.nome)}</b> — ${t('importar.etapas', { n: b.etapas })}${(im.mescladas || []).includes(b.id) ? ` <span class="badge ouro">${t('importar.juntada')}</span>` : ''}</div>`).join('')}`
    + `${(im.erros || []).length ? `<div>${t('importar.erros')}</div>${im.erros.map((x) => `<div class="mut">${esc(x)}</div>`).join('')}` : ''}</div>`;
  h += `<p class="mut">${t('aj.builds.icones')}</p></div>`;

  h += `<h2>${t('aj.celular')}</h2><div class="card">`;
  h += S.est.servidor
    ? `<div>${t('aj.celular.abra')} <b>${esc(S.est.servidor)}</b></div><div class="campo"><button data-acao="servidor-off">${t('aj.celular.desligar')}</button></div>`
    : `<div class="campo"><button data-acao="servidor-on"${c.modo_jogo ? ` disabled title="${t('aj.celular.modo_jogo')}"` : ''}>${t('aj.celular.ligar')}</button></div><p class="mut">${t('aj.celular.nota')}</p>`;
  h += '</div>';
  if ((S.est.avisos || []).length) h += `<h2>${t('aj.avisos')}</h2><div class="card alerta">${lista(S.est.avisos, 'av')}</div>`;
  return h;
};

// ---------------------------------------------------------------- busca
function montarIndice() {
  // um índice por idioma do texto da build; mostra o do idioma atual e busca nos dois
  const pt = indiceDe(localizar(S.raw || S.b, false)), en = indiceDe(localizar(S.raw || S.b, true));
  const atual = uiEn() ? en : pt, outro = uiEn() ? pt : en;
  S.indice = atual.map((e, i) => ({ ...e, n: e.n + ' ' + (outro[i]?.n || '') }));
}
function indiceDe(B) {
  const idx = [];
  // o texto mostrado segue o idioma; o índice guarda os nomes do jogo em PT e EN
  const add = (aba, id, texto, onde) => idx.push({ aba, id, texto: plain(texto), n: norm(plain(texto, true) + ' ' + plain(texto)), onde: plain(onde) });
  const nm = (n) => `{{${n}}}`;
  for (const ato of B.atos || []) for (const sec of ato.secoes || []) (sec.itens || []).forEach((it, i) => {
    if (sec.tipo === 'checklist') add(ato.id, `k-${ato.id}-${sec.id}-${it.id}`, it.texto, `${atoNome(ato)} · ${sec.titulo}`);
    else add(ato.id, `k-${ato.id}-${sec.id}-${i}`, it, `${atoNome(ato)} · ${sec.titulo}`);
  });
  const g = B.gemas || {};
  (g.habilidades || []).forEach((x, i) => add('gemas', `k-gema-${i}`, `${nm(x.nome)}: ${(x.suportes || []).map(nm).join(', ')}`, t('aba.gemas')));
  (g.espirito || []).forEach((x, i) => add('gemas', `k-esp-${i}`, `${nm(x.nome)} (${x.custo || ''}): ${x.texto || ''}`, `${t('aba.gemas')} · ${t('espirito')}`));
  ((B.ascendencia || {}).ordem || []).forEach((o, i) => add('asc', `k-asc-${i}`, `${(o.nos || []).map(nm).join(', ')} — ${o.texto || ''}`, t('aba.asc')));
  ((B.ascendencia || {}).defesas || []).forEach((x, i) => add('asc', `k-def-${i}`, x, `${t('aba.asc')} · ${t('asc.defesas')}`));
  ((B.arvore || {}).dicas || []).forEach((x, i) => add('arvore', `k-arv-${i}`, x, t('aba.arvore')));
  ((B.equipamento || {}).grupos || []).forEach((gr, gi) => (gr.itens || []).forEach((it, i) => add('equip', `k-eq-${gi}-${i}`, it.texto, `${t('aba.equip')} · ${gr.titulo}`)));
  ((B.rotacao || {}).combos || []).forEach((c, i) => add('rot', `k-rc-${i}`, `${c.titulo}: ${c.passos.map(nm).join(' → ')}`, t('aba.rot')));
  ((B.rotacao || {}).mecanica || []).forEach((x, i) => add('rot', `k-rm-${i}`, x, `${t('aba.rot')} · ${t('rot.ciclo')}`));
  ((B.novidades || {}).secoes || []).forEach((s, si) => (s.itens || []).forEach((x, i) => add('novas', `k-nv-${si}-${i}`, x, `${t('aba.novas')} · ${s.titulo}`)));
  return idx;
}
function renderBusca() {
  const termos = norm(S.busca).split(' ').filter(Boolean);
  const res = S.indice.filter((e) => termos.every((x) => e.n.includes(x))).slice(0, 60);
  let h = `<h2>${t('busca.titulo', { q: esc(S.busca), n: res.length })}</h2>`;
  h += res.map((e) => `<div class="card res" data-ir="${e.aba}" data-id="${esc(e.id)}"><div class="onde">${esc(e.onde)}</div>${esc(e.texto)}</div>`).join('')
    || `<div class="card pend">${t('busca.nada')}</div>`;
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
  if (S.aba === 'novas' || S.aba === 'ajustes') h = `<div class="painel">${h}</div>`;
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
  $('#ov-area').textContent = S.area ? `📍 ${nj(S.area.area)}` : `${atoNome(ato)} · ${S.b.nome}`;
  const mortes = (S.sessao?.mortes || []).length;
  const nv = nivelPersonagem();
  $('#ov-area').textContent += `${nv ? ` · ${t('nv')} ${nv}${nivelSuspeito() ? ' ⚠' : ''}` : ''}${mortes ? ' · ☠ ' + mortes : ''}`;
  $('#ov-area').title = nivelSuspeito() ? t('aviso.nivel_suspeito') : '';
  $('#ov-abas').innerHTML = OV_ABAS.map((id) => `<button role="tab" data-acao="ov-aba" data-v="${id}" aria-selected="${S.ovAba === id}"${S.ovAuto && S.ovAba === id ? ` class="auto" title="${t('ov.aba_auto')}"` : ''}>${t('ov.' + id)}</button>`).join('');
  if (S.ovAba !== 'agora') { $('#ov-corpo').innerHTML = avisosNivelHtml() + abaPainelHtml(S.ovAba); return; }
  let h = avisosNivelHtml();
  const o = S.ocr;
  if (o) h += `<div class="mut">${o.lendo ? t('ocr.lendo') : o.erro ? '⚠ ' + esc(o.erro) : t('ov.ocr', { n: o.marcados.length })}</div>`;
  h += `<h3>${t('agora.proximo_objetivo')}</h3>`;
  h += prox ? `<div class="ov-obj">${ck(prox.k, prox.it)}</div>` : `<div class="mut">${esc(ato?.pendente || t('ov.nada'))}</div>`;
  const mais = [...aqui, ...resto].filter((p) => p !== prox).slice(0, 2);
  if (mais.length) h += mais.map((p) => ck(p.k, p.it)).join('');
  h += `<h3>${t('agora.gemas')}</h3>${gemasCompactas()}`;
  const al = alertas()[0];
  if (al) h += `<div class="ov-al">⚠ ${al.h}</div>`;
  $('#ov-corpo').innerHTML = h;
}
// ---------------------------------------------------------------- abas automáticas do overlay
const chk = (id, v) => `<input type="checkbox" id="${id}"${v ? ' checked' : ''}>`;
const OV_ABAS = ['agora', 'inventario', 'gemas', 'arvore'];
const nomePainel = (p) => t('painel.' + p);
const TECLA_PADRAO = { inventario: 73, gemas: 71, arvore: 80 };
function nomeTecla(vk) {
  if ((vk >= 65 && vk <= 90) || (vk >= 48 && vk <= 57)) return String.fromCharCode(vk);
  if (vk >= 112 && vk <= 123) return 'F' + (vk - 111);
  return { 32: t('tecla.espaco'), 27: 'Esc', 9: 'Tab', 13: 'Enter', 192: "'", 220: ']', 186: 'Ç' }[vk] || t('tecla.n', { n: vk });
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
    if (S.ovAba === 'inventario') S.inv = localizar(await invoke('inventario_resumo'), uiEn());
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
  if (!v) return `<div class="mut">${t('carregando')}</div>`;
  let h = `<h3>${t('resistencias')}</h3><div class="inv-res">` + v.resistencias.map((r) => `<span class="${r.abaixo ? 'baixo' : ''}">${esc(t('res.' + r.chave))} ${Math.round(r.valor)}%</span>`).join('') + '</div>';
  if (v.resistencias.some((r) => r.abaixo)) h += `<div class="mut">${t('inv.vermelho', { n: v.resistencias[0]?.teto ?? 75 })}</div>`;
  h += `<h3>${t('aba.equip')}</h3>`;
  for (const l of v.linhas) {
    const it = l.item;
    h += `<div class="inv-l${l.fraco ? ' fraco' : ''}">${ico(l.icone, 'm')}<div class="inv-t"><div><b>${esc(l.nome)}</b>`;
    if (it) h += ` <span class="inv-item">${esc(it.nome || it.base)}</span> <span class="badge${l.fraco ? ' verm' : ''}">${t('slot.nota', { n: numero(l.nota) })}</span>${l.fraco ? ` <span class="fraco-t">${t('inv.mais_fraco')}</span>` : ''}`;
    h += '</div>';
    if (!l.comparavel) h += `<div class="mut">${l.dica ? fmt(tx(l.dica)) + ' · ' : ''}${t('slot.nao_compara')}</div>`;
    else if (!it) h += `<div class="mut">${t('inv.marque')}</div>`;
    if (l.procure.length) h += `<div class="inv-p">${t('procure')}: ${l.procure.map(esc).join(', ')}</div>`;
    h += '</div></div>';
  }
  return h;
}
function gemasPlanoHtml(v) {
  if (!v) return `<div class="mut">${t('carregando')}</div>`;
  const pegas = prog().gemas_pegas || [];
  const hab = (n) => (S.b.gemas?.habilidades || []).find((x) => x.nome === n) || { nome: n, suportes: [] };
  const abertas = gemasAbertas();
  let h = '';
  if (!v.nivel) h += `<div class="mut">${t('gp.sem_nivel')}</div>`;
  h += `<h3>${t('gp.proxima_uncut')}</h3><div class="card">`;
  for (const [k, rot] of [['skill', 'Uncut Skill Gem'], ['suporte', 'Uncut Support Gem'], ['espirito', 'Uncut Spirit Gem']]) {
    const u = v.uncut[k];
    h += `<div class="gp-u">${ico(rot, 'xs')}<span>${esc(nj(rot))} →</span>`;
    h += u ? `${ico(u.nome, 'xs')}<b>${esc(nj(u.nome))}</b>${u.liberada ? '' : ` <span class="mut">(${t('libera_nivel', { n: u.nivel })})</span>`}<button class="mini" data-acao="gema-pega" data-g="${esc(u.nome)}" title="${t('gp.peguei_dica')}">✓ ${t('peguei')}</button>`
      : `<span class="mut">${t('faca.todas_pegas')}</span>`;
    h += '</div>';
  }
  h += '</div>';
  const linha = (e) => {
    const ab = abertas.includes(e.nome);
    let r = `<div class="ov-gema gp${ab ? ' aberta' : ''}">${ico(e.nome, 'm')}<span class="nm">${njHtml(e.nome)}</span>${e.set ? `<span class="badge">${esc(e.set)}</span>` : ''}${pegas.includes(e.nome) ? `<span class="ok" title="${t('gp.ja_peguei')}">✓</span>` : ''}`
      + `<button class="seta-g" data-acao="gema-det" data-g="${esc(e.nome)}" aria-expanded="${ab}" title="${t(ab ? 'detalhes.fechar' : 'detalhes.ver')}">${ab ? '▾' : '▸'}</button></div>`;
    r += '<div class="gp-s">' + (e.suportes.length ? e.suportes.map((s) => s.vazio ? `<span class="mut">— ${t('vazio')}</span>`
      : `<span class="${s.liberada ? '' : 'bloq'}">→ ${ico(s.nome, 'xs')}${njHtml(s.nome)}${s.liberada ? '' : ` <small>${t('nv')} ${s.nivel}</small>`}</span>`).join('') : `<span class="mut">${t('gema.sem_suportes')}</span>`) + '</div>';
    return r + (ab ? gemaDetalhe(hab(e.nome)) : '');
  };
  const g = v.grupos;
  h += `<h3>${t('gp.ja')}${v.nivel ? ` (${v.nivel})` : ''}</h3>` + (g.ja.length ? g.ja.map(linha).join('') : `<div class="mut">${t('gp.nenhuma')}</div>`);
  if (v.proxima) {
    h += `<h3>${t('gp.proxima', { n: v.proxima.nivel })}</h3>` + g.proxima.map(linha).join('');
    const sups = v.proxima.nomes.filter((n) => !g.proxima.some((e) => e.nome === n));
    if (sups.length) h += `<div class="mut">${t('gemas.suportes')}: ${sups.map((n) => ico(n, 'xs') + esc(nj(n))).join(', ')}</div>`;
  }
  else if (v.nivel) h += `<div class="mut">${t('gp.todas_liberam')}</div>`;
  if (g.depois.length) h += `<h3>${t('gp.depois')}</h3>` + g.depois.map(linha).join('');
  return h;
}
function arvoreHtml() {
  const a = S.b.arvore || {};
  let h = `<h3>${t('arv.nos')}</h3>`;
  h += (a.notaveis || []).length ? `<ol>${a.notaveis.map((n) => `<li>${fmt(typeof n === 'string' ? n : n.nome || '')}</li>`).join('')}</ol>` : `<div class="card mut">${t('nao_informado')}</div>`;
  if (a.pontos) h += `<div class="mut">${fmt(a.pontos)}</div>`;
  if ((a.dicas || []).length) h += `<h3>${t('arv.dicas')}</h3>` + lista(a.dicas, 'arv-ov');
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
  let h = `<h2>${t('aa.titulo')}</h2><div class="card">`;
  h += `<label class="ck">${chk('cfg-paineis', c.ligado !== false)}<span>${t('aa.ligar')}</span></label>`;
  h += `<table class="tab-p"><tr><th>${t('aa.painel')}</th><th>${t('aa.tecla')}</th><th>${t('aa.calibracao')}</th></tr>`;
  for (const p of ['inventario', 'gemas', 'arvore']) {
    const grav = S.gravando === p;
    h += `<tr><td>${nomePainel(p)}</td><td><kbd>${grav ? '…' : esc(nomeTecla(teclaDe(p)))}</kbd> <button class="mini" data-acao="gravar-tecla" data-p="${p}">${t(grav ? 'aa.gravando' : 'aa.gravar')}</button></td><td>`;
    h += refs[p] ? `✓ ${t('aa.calibrado')} <button class="mini" data-acao="calibrar" data-p="${p}">${t('aa.refazer')}</button> <button class="mini" data-acao="apagar-calib" data-p="${p}">${t('aa.apagar')}</button>`
      : `<span class="mut">${t('nao')}</span> <button class="mini" data-acao="calibrar" data-p="${p}">${t('aa.calibrar')}</button>`;
    h += '</td></tr>';
  }
  h += '</table>';
  if (S.calib) h += `<div class="${S.calib.ok === false ? 'alerta' : 'aviso-cal'}">${esc(S.calib.msgLocal ? S.calib.msgLocal() : S.calib.msg)}${S.calib.etapa === 2 ? '' : ` <button class="mini" data-acao="cancelar-calib">${t('cancelar')}</button>`}</div>`;
  h += `<p class="mut">${t('aa.padroes')}</p>`;
  h += `<p class="mut">${t('aa.como')}</p>`;
  h += `<p class="mut">${t('aa.calibrar_como')}</p>`;
  return h + '</div>';
}

function atualizarStatus() {
  const st = $('#st-area');
  const nv = nivelPersonagem();
  const m = (S.sessao?.mortes || []).length;
  st.title = '';
  if (S.area) {
    const susp = nivelSuspeito(), parado = S.logMsg?.parado;
    st.textContent = `📍 ${nj(S.area.area)}${nv ? ` · ${t('nivel_n', { n: nv })}${susp ? ' ⚠' : ''}` : ''} · ${atoNome(atoPorId(S.ato))}${m ? ' · ☠ ' + m : ''}${parado ? ` · ⚠ ${t('log.parado')}` : ''}`;
    st.className = 'chip-local on' + (susp || parado ? ' suspeito' : '');
    st.title = [susp && t('aviso.nivel_suspeito'), parado && t('chip.parado')].filter(Boolean).join('\n');
  }
  else if (S.logMsg && !S.logMsg.ok) { st.textContent = '⚠ Client.txt'; st.className = 'chip-local suspeito'; st.title = S.logMsg.msg; }
  else { st.textContent = DESK ? `📍 ${t(S.est.config.client_txt ? 'chip.aguardando' : 'chip.desligada')}` : '📍'; st.className = 'chip-local'; }
  if (S.b) renderAbas();
}
function abrir(aba, alvo) {
  if (aba === 'atos') aba = S.ato || (S.b?.atos || [])[0]?.id;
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
  aplicarAparencia();
  if (m !== 'overlay') abrirAjuda(false);
  if (m === 'overlay') carregarAba(); else render();
}

// ---------------------------------------------------------------- eventos de dados
function onArea(ev, silencioso) {
  if (!ev || !ev.area) return;
  const antes = S.area;
  if (antes && S.b && norm(antes.area) !== norm(ev.area) && !silencioso) {
    for (const ato of S.b.atos || []) for (const x of itensDoAto(ato, true)) {
      if (itemNaArea(x.it, antes) && !marcado(x.k) && !S.perdidas.some((p) => p.k === x.k)) S.perdidas.push({ k: x.k, texto: x.it.texto, area: antes.area });
    }
    S.perdidas = S.perdidas.slice(-3);
  }
  S.area = ev;
  const a = atoDaArea(ev);
  if (a && a !== S.ato) { S.ato = a; prog().ato = a; salvarProg(); }
  verificarEtapa(silencioso || ev.inicial);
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
    S.raw = JSON.parse(await api.build(id));
    aplicarBuild();
  } catch (e) {
    $('#conteudo').innerHTML = `<div class="card alerta">${t('build.erro', { id: esc(id), erro: esc(e.message || e) })}</div>`;
    return;
  }
  S.bid = id;
  if ($('#sel-build')) $('#sel-build').value = id;
  S.etapa = null; S.avisoEtapa = null; S.etapaVista = null;
  montarFormas();
  S.ato = prog().ato || atoDaArea(S.area) || (S.b.atos || [])[0]?.id;
  if (S.area) { const a = atoDaArea(S.area); if (a) S.ato = a; }
  montarIndice();
  verificarEtapa(true);
  cfg({ build: id });
  if (DESK) S.itens = await invoke('definir_build', { id });
  await atualizarDados();
  document.title = `${S.b.nome} — PoE2 Build`;
  if (S.modo === 'overlay') renderOverlay(); else render();
}

function preencherBuilds() {
  const sel = $('#sel-build');
  sel.innerHTML = S.est.builds.map((b) => `<option value="${esc(b.id)}">${esc(b.nome)}${b.origem === 'usuario' ? ` (${t('build.minha')})` : ''}</option>`).join('');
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
    return `<optgroup label="${esc(atoNome(ato))}">${ops.map(([v, r]) => `<option value="${i + 1}|${esc(v)}">${esc(r)}</option>`).join('')}</optgroup>`;
  }).join('');
}
function codigosHtml() {
  const c = S.codigos;
  if (!DESK || !c) return '';
  const apr = c.aprendidos || {};
  const cods = Object.entries(apr.codigos || {});
  const desc = Object.entries(apr.desconhecidos || {});
  const icone = { ok: '✓', pendente: '…', conflito: '⚠' };
  let h = `<h2>${t('cod.titulo')}</h2><div class="card">`;
  h += `<p class="mut">${t('cod.nota')}</p>`;
  h += `<ul class="conf">${(c.confirmacoes || []).map((x) => `<li class="${esc(x.estado)}">${icone[x.estado] || ''} ${esc(x.texto)}</li>`).join('')}</ul>`;
  if (desc.length) {
    h += `<h3>${t('cod.desconhecidos', { n: desc.length })}</h3><div class="mut">${t('cod.desconhecidos.nota')}</div>`;
    const ops = opcoesAreas();
    h += desc.map(([cod, d]) => `<div class="campo desc"><code>${esc(cod)}</code> “${esc(d.nome)}” `
      + `<select id="sel-cod-${esc(cod)}"><option value="">${t('cod.escolha')}</option>${ops}</select> `
      + `<button class="mini" data-acao="associar-cod" data-v="${esc(cod)}">${t('cod.associar')}</button> `
      + `<button class="mini" data-acao="ignorar-cod" data-v="${esc(cod)}">${t('cod.ignorar')}</button></div>`).join('');
  }
  if (cods.length) {
    h += `<details><summary>${t('cod.aprendidos', { n: cods.length })}</summary><table class="tab"><tr><th>${t('cod.codigo')}</th><th>${t('cod.no_log')}</th><th>${t('cod.area_build')}</th><th>${t('sessao.ato')}</th><th></th></tr>`
      + cods.sort((a, b) => a[0].localeCompare(b[0], undefined, { numeric: true }))
        .map(([k, v]) => `<tr><td><code>${esc(k)}</code></td><td>${esc(v.nome)}</td><td>${esc(nj(v.area))}</td><td>${esc(v.ato)}</td><td class="mut">${v.origem === 'manual' ? t('cod.manual') : ''}</td></tr>`).join('')
      + '</table></details>';
  } else h += `<div class="mut">${t('cod.nenhum')}</div>`;
  h += `<div class="campo"><button data-acao="exportar-cod">${t('cod.exportar')}</button></div>`;
  if (S.exportCod != null) h += `<textarea id="txt-export" rows="10" readonly>${esc(S.exportCod)}</textarea><div class="mut">${esc(S.exportMsg || '')}</div>`;
  return h + '</div>';
}

// ---------------------------------------------------------------- Client.txt e personagem
const dataHora = (ms) => (ms ? new Date(ms).toLocaleString(uiEn() ? 'en-US' : 'pt-BR') : '?');
function haQuanto(ms) {
  if (!ms) return '';
  const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
  return t('ha', { q: s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min` : `${Math.floor(s / 3600)} h` });
}
function logInfoHtml() {
  const i = S.logMsg;
  if (!i) return '';
  let h = `<div class="${i.ok && !i.parado ? '' : 'alerta'}">${i.parado ? '⚠ ' : ''}${esc(i.msg)}</div>`;
  if (i.ok) {
    h += `<div class="mut">${t('log.modificado', { data: esc(dataHora(i.modificado)), ha: esc(haQuanto(i.modificado)) })}</div>`;
    if (i.ultima_linha) h += `<div class="mut">${t('log.ultima_linha')}</div><code class="linha-log">${esc(i.ultima_linha)}</code>`;
  }
  if (i.parado) {
    h += `<div class="alerta">${t('log.parado_texto')}</div>`;
    const sug = i.sugestoes || [];
    h += sug.length ? `<div class="mut">${t('log.outros')}</div>${sug.map((x) => `<div class="campo"><code>${esc(x.caminho)}</code> <span class="mut">${esc(haQuanto(x.modificado))}</span><button data-acao="usar-log" data-v="${esc(x.caminho)}">${t('usar')}</button></div>`).join('')}`
      : `<div class="mut">${t('log.nenhum_outro')}</div>`;
  }
  return h;
}
function personagensHtml() {
  const p = S.personagens;
  if (!DESK || !S.est.config.client_txt) return '';
  let h = `<h2>${t('pers.titulo')}</h2><div class="card">`;
  h += `<p class="mut">${t('pers.nota')}</p>`;
  const auto = !p?.escolhido;
  h += `<label class="ck"><input type="radio" name="pers" data-pers=""${auto ? ' checked' : ''}><span>${t('pers.auto', { classe: esc((S.b?.classes_log || [S.b?.classe || t('pers.da_classe')])[0]) })}${auto && p?.ativo ? ` (${t('pers.agora')} <b>${esc(p.ativo)}</b>)` : ''}</span></label>`;
  for (const x of p?.lista || []) {
    h += `<label class="ck"><input type="radio" name="pers" data-pers="${esc(x.nome)}"${!auto && p.escolhido === x.nome ? ' checked' : ''}>`
      + `<span><b>${esc(x.nome)}</b> · ${esc(x.classe)} · ${t('nivel_n', { n: esc(x.nivel) })}${x.nome === p.ativo ? ` <span class="badge ouro">${t('pers.acompanhando')}</span>` : ''}</span></label>`;
  }
  if (!(p?.lista || []).length) h += `<div class="mut">${t('pers.nenhum')}</div>`;
  return h + '</div>';
}
// nível do personagem muito longe do nível da área: provavelmente é outro personagem ou outro arquivo
function nivelSuspeito() {
  const nv = nivelPersonagem();
  const na = S.area?.nivel;
  return nv && na && Math.abs(nv - na) > 15;
}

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
  S.perdidas = S.perdidas.filter((p) => p.k !== k);
  if (S.modo === 'overlay') { renderOverlay(); return; }
  const l = document.getElementById('k-' + k.replace(/\//g, '-'));
  l?.classList.toggle('feito', v);
  renderAbas();
  // recompensas e plano dependem das marcas: recalcula e redesenha (sem perder a rolagem)
  // espera o progresso ser salvo (300 ms) para o Rust ver as marcas nas resistências
  clearTimeout(tDados);
  tDados = setTimeout(() => atualizarDados().then(() => { const c = $('#conteudo'), y = c.scrollTop; render(); c.scrollTop = y; }), 400);
}
// troca de idioma: vale na hora (interface, overlay, seta de itens e textos vindos do Rust)
async function trocarIdioma(m) {
  cfg({ idioma: m });
  await carregarIdioma();
  if (S.raw) aplicarBuild();
  preencherBuilds();
  montarIndice();
  if (DESK) {
    await invoke('definir_idioma', { modo: m });
    S.itens = await invoke('definir_build', { id: S.bid });
    await atualizarDados();
  }
  if (S.modo === 'overlay') renderOverlay(); else render();
}
document.addEventListener('change', (e) => {
  const t = e.target;
  if (t.matches('input[data-idioma]')) { trocarIdioma(t.dataset.idioma); return; }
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
  // na hora (só CSS); a seta e o arquivo de configuração no "change"
  if (t.id === 'ov-fundo' || t.id === 'ov-op') {
    S.est.config.ov_fundo = +t.value;
    if ($('#ov-fundo-v')) $('#ov-fundo-v').textContent = t.value + '%';
    aplicarAparencia();
  } else if (t.id === 'ov-texto') {
    S.est.config.ov_texto = +t.value;
    $('#ov-texto-v').textContent = t.value + '%';
    aplicarAparencia();
  }
});
document.addEventListener('change', (e) => {
  const id = e.target.id;
  if (id === 'ov-fundo' || id === 'ov-op') cfg({ ov_fundo: +e.target.value });
  else if (id === 'ov-texto') cfg({ ov_texto: +e.target.value });
  else if (id === 'ov-mouse') { cfg({ ov_fundo_mouse: e.target.checked }); aplicarAparencia(); }
  else if (id === 'ov-transp') { cfg({ ov_transparente: e.target.checked }); render(); }
});
window.addEventListener('blur', () => { if (S.gravAt) cancelarGravacao(); });

let tBusca = 0;
$('#busca').addEventListener('input', (e) => {
  clearTimeout(tBusca);
  tBusca = setTimeout(() => { S.busca = e.target.value.trim(); render(); $('#conteudo').scrollTop = 0; }, 150);
});
document.addEventListener('keydown', (e) => {
  if (S.gravAt) {
    e.preventDefault(); e.stopPropagation();
    const tec = teclaDoEvento(e);
    if (!tec) return; // só o modificador: espera a tecla
    if (tec === 'Escape' && S.gravAt !== 'atalho_limpar') { cancelarGravacao(); return; }
    salvarAtalho(S.gravAt, tec);
    return;
  }
  if (S.gravando) {
    e.preventDefault(); e.stopPropagation();
    const p = S.gravando; S.gravando = null;
    if (e.key === 'Escape' || ['Control', 'Shift', 'Alt'].includes(e.key)) { render(); return; }
    invoke('paineis_ajustar', { patch: { teclas: { [p]: e.keyCode } } }).then((v) => { S.est.config.paineis = v; render(); });
    return;
  }
  const tec = normTecla(teclaDoEvento(e));
  if (!$('#ajuda').hidden && (e.key === 'Escape' || tec === normTecla(teclaAt('atalho_limpar')))) { abrirAjuda(false); return; }
  if (tec === normTecla(teclaAt('atalho_busca')) && S.modo !== 'overlay') { e.preventDefault(); $('#busca').focus(); $('#busca').select(); }
  else if (tec === normTecla(teclaAt('atalho_limpar')) && S.busca) { S.busca = ''; $('#busca').value = ''; render(); }
});

document.addEventListener('click', async (e) => {
  if (e.target.id === 'ajuda') return abrirAjuda(false); // clique fora da caixa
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
    case 'etapa': S.etapa = b.dataset.v; render(); break;
    case 'perdida-ok': e.preventDefault(); S.perdidas.splice(+b.dataset.i, 1); if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'perdida-peguei': { e.preventDefault(); const p = S.perdidas[+b.dataset.i]; if (p) marcar(p.k, true); break; }
    case 'gema-pega': alternarGemaPega(b.dataset.g); atualizarDados().then(() => { if (S.modo !== 'overlay') render(); }); break;
    case 'gravar-tecla': S.gravando = S.gravando === b.dataset.p ? null : b.dataset.p; render(); break;
    case 'tecla-padrao': invoke('paineis_ajustar', { patch: { teclas: { [b.dataset.p]: null } } }).then((v) => { S.est.config.paineis = v; render(); }); break;
    case 'gravar-atalho': gravarAtalho(b.dataset.k); break;
    case 'atalho-padrao': salvarAtalho(b.dataset.k, null); break;
    case 'ajuda': abrirAjuda($('#ajuda').hidden); break;
    case 'reiniciar': invoke('reiniciar'); break;
    case 'ajuda-fechar': abrirAjuda(false); break;
    case 'ajuda-editar': abrirAjuda(false); abrir('ajustes', 'atalhos'); break;
    case 'calibrar':
      await invoke('calibrar_painel', { painel: b.dataset.p });
      { const p = b.dataset.p; S.calib = { painel: p, etapa: 0, msgLocal: () => t('aa.calib_inicio', { painel: nomePainel(p), tecla: nomeTecla(teclaDe(p)) }) }; }
      render(); break;
    case 'cancelar-calib': await invoke('cancelar_calibracao'); S.calib = null; render(); break;
    case 'apagar-calib': S.est.config.paineis = await invoke('apagar_calibracao', { painel: b.dataset.p }); render(); break;
    case 'gema-det': alternarGema(b.dataset.g); if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'desfazer-auto': e.preventDefault(); desfazerAuto(b.dataset.k); salvarProg(); if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'ok-etapa': S.avisoEtapa = null; if (S.modo === 'overlay') renderOverlay(); else render(); break;
    case 'importar-build': {
      try {
        const r = await invoke('importar_build');
        if (!r) break;
        S.importacao = r;
        await recarregarEstado();
        const b0 = r.builds?.[0];
        if (b0) await carregarBuild(b0.id);
        abrir('ajustes');
      } catch (err) { S.importacao = { erros: [String(err)], builds: [] }; render(); }
      break;
    }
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
      try { await navigator.clipboard.writeText(S.exportCod); S.exportMsg = t('cod.copiado'); }
      catch (_) { S.exportMsg = t('cod.copie'); }
      render(); break;
    }
    case 'pasta-builds': invoke('abrir_pasta_builds'); break;
    case 'recarregar': await recarregarEstado(); await carregarBuild(S.bid); break;
    case 'servidor-on':
    case 'servidor-off':
      try { S.est.servidor = await invoke('servidor', { ligar: b.dataset.acao === 'servidor-on' }); }
      catch (err) { S.est.avisos = [...(S.est.avisos || []), t('servidor') + ': ' + err]; }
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
    await carregarIdioma();
    preencherBuilds();
  } catch (e) {
    $('#conteudo').innerHTML = `<div class="card alerta">${esc(t('erro_iniciar'))} ${esc(e.message || e)}</div>`;
    return;
  }
  if (!DESK) { $('#bt-overlay').hidden = true; $('#bt-aj').hidden = true; $('#bt-ajuda').hidden = true; }
  else try { S.versao = await T.app.getVersion(); } catch (_) { /* sem versão */ }
  const c = S.est.config;
  S.aba = c.aba || 'agora';
  if (!DESK && S.aba === 'ajustes') S.aba = 'agora';
  S.area = S.est.area || null;
  const id = (S.est.builds.find((b) => b.id === c.build) || S.est.builds[0])?.id;
  if (!id) { $('#conteudo').innerHTML = `<div class="card alerta">${t('sem_build')}</div>`; return; }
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
    T.event.listen('nivel', (e) => { onNivel(e.payload); atualizarDados().then(() => { if (S.modo === 'overlay') { if (S.ovAba !== 'agora') carregarAba(); } else if (['agora', 'gemas'].includes(S.aba)) render(); }); });
    T.event.listen('personagens', (e) => { S.personagens = e.payload; if (S.aba === 'ajustes' && S.modo !== 'overlay') render(); });
    T.event.listen('sessao', (e) => {
      S.sessao = e.payload;
      if (S.modo === 'overlay') renderOverlay(); else if (S.aba === 'agora') render(); else atualizarStatus();
    });
    T.event.listen('itens', (e) => { onItens(e.payload); atualizarDados().then(() => { if (S.modo === 'overlay') { if (S.ovAba === 'inventario') carregarAba(); } else if (['agora', 'equip'].includes(S.aba)) render(); }); });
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
