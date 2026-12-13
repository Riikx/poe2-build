#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod abas;
mod i18n;
mod clip;
mod codigos;
mod etapas;
mod falas;
mod itens;
mod logwatch;
#[cfg(windows)]
mod ocr;
mod paineis;
mod server;
mod winutil;

use serde_json::{json, Map, Value};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use tauri::http::{Response, StatusCode};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

// ---------------------------------------------------------------------------
// Estado compartilhado
// ---------------------------------------------------------------------------

pub struct Core {
    dados: PathBuf,         // %APPDATA%\com.poe2build.app
    recursos: Vec<PathBuf>, // pastas com builds/ e icons/ empacotadas
    config: Mutex<Value>,
    pub area: Mutex<Value>,
    modo: Mutex<String>,
    log: Mutex<Option<logwatch::Handle>>,
    servidor: Mutex<Option<server::Handle>>,
    atalhos: Mutex<Vec<(Shortcut, &'static str)>>,
    avisos: Mutex<Vec<String>>,
    sessao: Mutex<Value>,
    itens: Mutex<Itens>,
    build_json: Mutex<Value>,  // build atual (para aprender códigos de área)
    aprendidos: Mutex<Value>,  // aprendidos.json
    falas_visita: Mutex<std::collections::HashSet<String>>, // NPCs que já marcaram algo nesta visita à área
    personagens: Mutex<Vec<logwatch::Personagem>>, // vistos nas linhas de nível do log
    log_info: Mutex<Value>,                         // caminho, modificação, última linha, parado
    transparente: bool, // "Fundo transparente" valendo nesta execução (trocar pede reiniciar)
}

/// Estado da comparação de itens (Ctrl+C).
#[derive(Default)]
struct Itens {
    build: String,
    pesos: itens::Pesos,
    pesos_json: Value,
    pesos_base: Value,     // da build ou do usuário, sem o que a etapa acrescenta
    etapa: Option<usize>,  // etapa do guia usada nos pesos
    equipados: HashMap<String, (String, itens::Item)>, // espaço -> (texto copiado, item)
    ultimo: Option<(String, itens::Item, itens::Resultado)>,
}

fn agora_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn escrever_atomico(p: &Path, conteudo: &[u8]) {
    let tmp = p.with_extension("tmp");
    if fs::write(&tmp, conteudo).is_ok() {
        let _ = fs::rename(&tmp, p);
    }
}

fn ler_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}

/// 1.7.1: a "opacidade" da janela inteira virou só a do fundo do overlay.
fn migrar_config(c: &mut Value) {
    if let Some(op) = c.get("opacidade").and_then(|v| v.as_f64()) {
        c["ov_fundo"] = json!((op * 100.0).round().clamp(0.0, 100.0) as u64);
    }
    if let Some(o) = c.as_object_mut() {
        o.remove("opacidade");
    }
}

/// Flags do WebView2 sem a placa de vídeo (1.7.0) e com composição na GPU (fundo transparente).
const GPU_DESLIGADA: &str = "--disable-gpu --disable-gpu-compositing";
const GPU_COMPOSICAO: &str = "--in-process-gpu --disable-gpu-rasterization";

/// Argumentos do WebView2 para o modo escolhido, a partir dos do tauri.conf.json.
fn args_navegador(base: &str, transparente: bool) -> String {
    let sem: String = base.replace(GPU_COMPOSICAO, "").replace(GPU_DESLIGADA, "").split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{sem} {}", if transparente { GPU_COMPOSICAO } else { GPU_DESLIGADA })
}

/// A janela é criada aqui (e não pelo tauri.conf.json) porque as flags do WebView2 e a transparência
/// dependem de "Fundo transparente".
fn criar_janela(app: &tauri::App, transparente: bool) -> tauri::Result<()> {
    let mut conf = app.config().app.windows.iter().find(|w| w.label == "main").cloned().expect("janela main no tauri.conf.json");
    conf.create = true;
    let base = conf.additional_browser_args.clone().unwrap_or_default();
    let mut b = tauri::WebviewWindowBuilder::from_config(app.handle(), &conf)?
        .additional_browser_args(&args_navegador(&base, transparente))
        .transparent(transparente);
    if !transparente {
        b = b.background_color(tauri::window::Color(0x0b, 0x0a, 0x08, 255));
    }
    b.build()?;
    Ok(())
}

/// Atalhos globais: chave na config, ação.
const ATALHOS_GLOBAIS: [(&str, &str); 6] = [
    ("atalho_mostrar", "mostrar"),
    ("atalho_modo", "modo"),
    ("atalho_equipar", "equipar"),
    ("atalho_fixar", "fixar"),
    ("atalho_fechar", "fechar"),
    ("atalho_ler_tela", "ler_tela"),
];
/// Atalhos de dentro do app (o JS trata; aqui só guardamos).
const ATALHOS_APP: [&str; 2] = ["atalho_busca", "atalho_limpar"];

/// Confere um atalho global novo: precisa ser válido e não repetir outro global.
/// Devolve a chave do outro atalho em caso de repetição.
fn conferir_atalho(cfg: &Value, chave: &str, tecla: &str) -> Result<(), String> {
    let novo = Shortcut::from_str(tecla).map_err(|_| "invalido".to_string())?;
    for (k, _) in ATALHOS_GLOBAIS {
        if k == chave {
            continue;
        }
        if let Some(t) = cfg[k].as_str() {
            if Shortcut::from_str(t).map(|s| s == novo).unwrap_or(false) {
                return Err(format!("repetido:{k}"));
            }
        }
    }
    Ok(())
}

fn config_padrao() -> Value {
    json!({
        "client_txt": null,
        "idioma": "misto",
        // overlay: opacidade só do fundo (0–100), do texto e ícones (60–100) e fundo a 90% com o mouse em cima
        "ov_fundo": 88,
        "ov_texto": 100,
        "ov_fundo_mouse": true,
        // fundo transparente de verdade: o WebView2 compõe a página na placa de vídeo (mais memória);
        // desligado = modo da 1.7.0 (fundo sólido, sem GPU). Vale ao reiniciar.
        "ov_transparente": true,
        "modo": "completo",
        "geo_completo": null,
        "geo_overlay": null,
        "build": null,
        "aba": "agora",
        "atalho_mostrar": "Ctrl+Shift+B",
        "atalho_modo": "Ctrl+Shift+O",
        "atalho_equipar": "Ctrl+Shift+E",
        "atalho_fixar": "Ctrl+Shift+F",
        "atalho_fechar": "Ctrl+Shift+X",
        "atalho_ler_tela": "Ctrl+Shift+S",
        // dentro do app (não são globais)
        "atalho_busca": "Ctrl+F",
        "atalho_limpar": "Escape",
        "porta_celular": 8765,
        "itens_ativo": true,
        "limite_pct": 10,
        "seta_seg": 4,
        "atributos": null,
        "nivel_manual": null,
        "res_extra": {"res_fogo": 0, "res_frio": 0, "res_raio": 0, "res_caos": 0},
        "personagem": "",
        "modo_jogo": false,
        "pesos_usuario": {},
        // abas automáticas do overlay (teclas: código virtual do Windows; refs: calibração)
        "paineis": {"ligado": true, "pausar_modo_jogo": false, "teclas": {}, "refs": {}}
    })
}

impl Core {
    fn pastas_builds(&self) -> Vec<(PathBuf, &'static str)> {
        let mut v = vec![(self.dados.join("builds"), "usuario")];
        for r in &self.recursos {
            v.push((r.join("builds"), "app"));
        }
        v
    }

    fn listar_builds(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for (pasta, origem) in self.pastas_builds() {
            let Ok(rd) = fs::read_dir(&pasta) else { continue };
            let mut arqs: Vec<_> = rd.flatten().map(|e| e.path()).collect();
            arqs.sort();
            for p in arqs {
                if p.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let Some(v) = ler_json(&p) else {
                    self.avisos
                        .lock()
                        .unwrap()
                        .push(i18n::trf("aviso.json_invalido", &[("arq", &p.display())]));
                    continue;
                };
                let id = v["id"]
                    .as_str()
                    .map(String::from)
                    .unwrap_or_else(|| p.file_stem().unwrap().to_string_lossy().into());
                if out.iter().any(|b| b["id"] == id) {
                    continue; // a pasta do usuário tem prioridade
                }
                out.push(json!({
                    "id": id,
                    "nome": v["nome"].as_str().unwrap_or(&id),
                    "origem": origem,
                    "arquivo": p.to_string_lossy(),
                }));
            }
        }
        out
    }

    pub fn carregar_build(&self, id: &str) -> Result<String, String> {
        for b in self.listar_builds() {
            if b["id"] == id {
                let txt = fs::read_to_string(b["arquivo"].as_str().unwrap()).map_err(|e| e.to_string())?;
                // etapas: afixos sugeridos ganham o texto em português
                if txt.contains("\"etapas\"") {
                    if let Ok(mut v) = serde_json::from_str::<Value>(&txt) {
                        etapas::enriquecer(&mut v);
                        return Ok(v.to_string());
                    }
                }
                return Ok(txt);
            }
        }
        Err(i18n::trf("aviso.build_nao_achada", &[("id", &id)]))
    }

    fn pastas_icones(&self) -> Vec<PathBuf> {
        let mut v = vec![self.dados.join("icons")];
        for r in &self.recursos {
            v.push(r.join("icons"));
        }
        v
    }

    fn listar_icones(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for p in self.pastas_icones() {
            if let Ok(rd) = fs::read_dir(p) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.ends_with(".webp") && !v.contains(&n) {
                        v.push(n);
                    }
                }
            }
        }
        v
    }

    pub fn icone(&self, nome: &str) -> Option<Vec<u8>> {
        let nome = nome.split(['?', '#']).next()?;
        if nome.is_empty() || !nome.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_') || nome.contains("..") {
            return None;
        }
        self.pastas_icones().into_iter().find_map(|p| fs::read(p.join(nome)).ok())
    }

    fn progresso(&self) -> Value {
        ler_json(&self.dados.join("progresso.json")).unwrap_or_else(|| json!({}))
    }

    pub fn salvar_progresso(&self, v: &Value) {
        escrever_atomico(&self.dados.join("progresso.json"), serde_json::to_string_pretty(v).unwrap().as_bytes());
    }

    fn salvar_config(&self) {
        let c = self.config.lock().unwrap().clone();
        escrever_atomico(&self.dados.join("config.json"), serde_json::to_string_pretty(&c).unwrap().as_bytes());
    }

    fn cfg(&self, k: &str) -> Value {
        self.config.lock().unwrap()[k].clone()
    }

    fn set_cfg(&self, k: &str, v: Value) {
        self.config.lock().unwrap()[k] = v;
    }

    pub fn estado(&self, desktop: bool) -> Value {
        json!({
            "desktop": desktop,
            "config": self.config.lock().unwrap().clone(),
            "progresso": self.progresso(),
            "builds": self.listar_builds(),
            "icones": self.listar_icones(),
            "area": self.area.lock().unwrap().clone(),
            "modo": self.modo.lock().unwrap().clone(),
            "servidor": self.servidor.lock().unwrap().as_ref().map(|s| s.url.clone()),
            "sugestoes_log": if desktop { sugestoes_log() } else { vec![] },
            "pasta_dados": self.dados.to_string_lossy(),
            "avisos": self.avisos.lock().unwrap().clone(),
            "sessao": self.sessao.lock().unwrap().clone(),
            "itens": self.itens_estado(),
            "codigos": self.codigos_estado(),
            "personagens": self.personagens_estado(),
            "log_info": self.log_info.lock().unwrap().clone(),
            "transparente_ativo": self.transparente,
        })
    }

    // ------------------------------------------------------------ itens
    fn definir_build(&self, id: &str) {
        let b: Value = self.carregar_build(id).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let usuario = self.cfg("pesos_usuario")[id].clone();
        let pj = if usuario.is_object() { usuario } else { b["pesosItens"].clone() };
        {
            let mut it = self.itens.lock().unwrap();
            it.build = id.to_string();
            it.pesos = itens::Pesos::de_json(&pj);
            it.pesos_json = pj.clone();
            it.pesos_base = pj;
            it.etapa = None;
        }
        *self.build_json.lock().unwrap() = b;
        self.aplicar_etapa();
    }

    /// Etapa do guia pelo ato do Client.txt (ou nível): os afixos sugeridos entram nos pesos da seta.
    /// Devolve true se a etapa mudou.
    fn aplicar_etapa(&self) -> bool {
        let nivel = self.contexto_nivel();
        let b = self.build_json.lock().unwrap();
        // ato da área do Client.txt; sem ela, o ato marcado no progresso (mesma regra da interface)
        let ato = self.area.lock().unwrap()["ato"].as_u64().unwrap_or_else(|| {
            let id = b["id"].as_str().unwrap_or("");
            self.progresso()[id]["ato"].as_str().map(|a| a.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0)).unwrap_or(0)
        }) as u32;
        let idx = etapas::indice(&b, ato, nivel);
        let mut it = self.itens.lock().unwrap();
        if idx == it.etapa {
            return false;
        }
        let pj = match idx {
            Some(i) => etapas::pesos(&it.pesos_base, &b["etapas"][i]),
            None => it.pesos_base.clone(),
        };
        it.pesos = itens::Pesos::de_json(&pj);
        it.pesos_json = pj;
        it.etapa = idx;
        true
    }

    fn contexto_nivel(&self) -> u32 {
        let manual = self.config.lock().unwrap()["nivel_manual"].as_u64();
        manual.or_else(|| self.sessao.lock().unwrap()["nivel"].as_u64()).unwrap_or(0) as u32
    }

    // ------------------------------------------------------------ códigos de área
    /// Aprende/usa o código da área (mesmo evento do tail). Acerta "ato" pelo que foi
    /// aprendido (vale mais que o prefixo) e põe "canonica" (nome da área na build).
    /// Devolve true se aprendidos.json mudou.
    fn resolver_area(&self, v: &mut Value) -> bool {
        let (Some(cod), Some(nome)) = (v["codigo"].as_str().map(String::from), v["area"].as_str().map(String::from)) else { return false };
        let b = self.build_json.lock().unwrap();
        let mut apr = self.aprendidos.lock().unwrap();
        let (r, mudou) = codigos::processar(&b, &mut apr, &cod, &nome);
        if let codigos::Resultado::Conhecido(n, a) | codigos::Resultado::Aprendido(n, a) = r {
            v["ato"] = json!(n);
            v["canonica"] = json!(a);
        }
        if mudou {
            escrever_atomico(&self.dados.join("aprendidos.json"), serde_json::to_string_pretty(&*apr).unwrap().as_bytes());
        }
        mudou
    }

    // ------------------------------------------------------------ personagem acompanhado
    /// Classes que contam como "da build" no automático (Shadow/Sombra…).
    fn classes_build(&self) -> Vec<String> {
        let b = self.build_json.lock().unwrap();
        let mut v: Vec<String> = b["classes_log"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        for k in ["classe", "classe_ascendencia"] {
            if let Some(c) = b[k].as_str() {
                v.push(c.to_string());
            }
        }
        v
    }

    fn ativo(&self) -> Option<String> {
        let escolhido = self.cfg("personagem").as_str().map(String::from);
        logwatch::ativo(&self.personagens.lock().unwrap(), escolhido.as_deref(), &self.classes_build())
    }

    fn personagens_estado(&self) -> Value {
        let mut l = self.personagens.lock().unwrap().clone();
        l.sort_by(|a, b| b.ordem.cmp(&a.ordem));
        json!({
            "lista": l.iter().map(|p| json!({"nome": p.nome, "classe": p.classe, "nivel": p.nivel})).collect::<Vec<_>>(),
            "ativo": self.ativo(),
            "escolhido": self.cfg("personagem"),
        })
    }

    /// Põe na sessão o nível do personagem acompanhado (nunca o de outro). Devolve o evento "nivel".
    fn sincronizar_ativo(&self) -> Value {
        let ativo = self.ativo();
        let p = ativo.as_ref().and_then(|a| self.personagens.lock().unwrap().iter().find(|p| &p.nome == a).cloned());
        let mut s = self.sessao.lock().unwrap();
        s["personagem"] = json!(ativo);
        s["classe"] = json!(p.as_ref().map(|p| p.classe.clone()));
        s["nivel"] = json!(p.as_ref().map(|p| p.nivel));
        json!({"nome": ativo, "classe": s["classe"], "nivel": s["nivel"], "anterior": null, "inicial": true})
    }

    /// Linha de nível do log: atualiza a lista; só o personagem acompanhado mexe na sessão.
    fn subiu_nivel(&self, nome: String, classe: String, nivel: u32, inicial: bool) -> Option<Value> {
        let antes = self.ativo();
        {
            let mut l = self.personagens.lock().unwrap();
            let ordem = l.iter().map(|p| p.ordem).max().unwrap_or(0) + 1;
            match l.iter_mut().find(|p| p.nome == nome) {
                Some(p) => *p = logwatch::Personagem { nome: nome.clone(), classe: classe.clone(), nivel, ordem },
                None => l.push(logwatch::Personagem { nome: nome.clone(), classe: classe.clone(), nivel, ordem }),
            }
        }
        let agora = self.ativo();
        if agora.as_deref() == Some(nome.as_str()) && antes == agora {
            let mut s = self.sessao.lock().unwrap();
            let anterior = s["nivel"].clone();
            s["personagem"] = json!(nome);
            s["classe"] = json!(classe);
            s["nivel"] = json!(nivel);
            return Some(json!({"nome": nome, "classe": classe, "nivel": nivel, "anterior": anterior, "inicial": inicial}));
        }
        if antes != agora {
            return Some(self.sincronizar_ativo()); // o automático trocou de personagem
        }
        None
    }

    /// Fala de NPC no log: marca o objetivo (ver falas.rs). Devolve (chave, progresso novo).
    fn npc_falou(&self, npc: &str) -> Option<(String, Value)> {
        let chave = codigos::norm(npc);
        if self.falas_visita.lock().unwrap().contains(&chave) {
            return None;
        }
        let area = self.area.lock().unwrap().clone();
        let bid = self.itens.lock().unwrap().build.clone();
        let mut prog = self.progresso();
        if !prog.is_object() {
            prog = json!({});
        }
        let mut pb = prog[&bid].take();
        let k = falas::marcar(&self.build_json.lock().unwrap(), &mut pb, &area, npc, agora_ms())?;
        prog[&bid] = pb;
        self.falas_visita.lock().unwrap().insert(chave);
        self.salvar_progresso(&prog);
        Some((k, prog))
    }

    fn salvar_aprendidos(&self) {
        let apr = self.aprendidos.lock().unwrap();
        escrever_atomico(&self.dados.join("aprendidos.json"), serde_json::to_string_pretty(&*apr).unwrap().as_bytes());
    }

    fn codigos_estado(&self) -> Value {
        let b = self.build_json.lock().unwrap();
        let apr = self.aprendidos.lock().unwrap();
        json!({"aprendidos": *apr, "confirmacoes": codigos::confirmacoes(&b, &apr)})
    }

    fn contexto(&self) -> itens::Contexto {
        let c = self.config.lock().unwrap();
        let nivel = c["nivel_manual"].as_u64().or_else(|| self.sessao.lock().unwrap()["nivel"].as_u64()).unwrap_or(0) as u32;
        let a = &c["atributos"];
        let atributos = a.is_object().then(|| [a["for"].as_u64().unwrap_or(0) as u32, a["des"].as_u64().unwrap_or(0) as u32, a["int"].as_u64().unwrap_or(0) as u32]);
        let mut extra = HashMap::new();
        if let Some(o) = c["res_extra"].as_object() {
            for (k, v) in o {
                extra.insert(k.clone(), v.as_f64().unwrap_or(0.0));
            }
        }
        let limite_pct = c["limite_pct"].as_f64().unwrap_or(10.0);
        drop(c);
        // resistências de recompensas de missão já marcadas nas checklists
        let r = self.recompensas();
        for k in ["res_fogo", "res_frio", "res_raio"] {
            *extra.entry(k.to_string()).or_insert(0.0) += r[k]["obtido"].as_f64().unwrap_or(0.0);
        }
        itens::Contexto { nivel, atributos, extra, limite_pct }
    }

    fn recompensas(&self) -> Value {
        let b = self.build_json.lock().unwrap().clone();
        let id = b["id"].as_str().unwrap_or("").to_string();
        let prog = self.progresso();
        let checks: std::collections::HashSet<String> =
            prog[&id]["checks"].as_object().map(|o| o.iter().filter(|(_, v)| v.as_bool() == Some(true)).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
        abas::recompensas(&b, &checks)
    }

    fn equipados(&self) -> HashMap<String, itens::Item> {
        self.itens.lock().unwrap().equipados.iter().map(|(k, v)| (k.clone(), v.1.clone())).collect()
    }

    pub fn avaliar_texto(&self, txt: &str) -> Option<(itens::Item, itens::Resultado)> {
        let item = itens::ler(txt)?;
        let ctx = self.contexto();
        let eq = self.equipados();
        let pesos = self.itens.lock().unwrap().pesos.clone();
        let r = itens::avaliar(&item, &eq, &pesos, &ctx);
        self.itens.lock().unwrap().ultimo = Some((txt.to_string(), item.clone(), r.clone()));
        Some((item, r))
    }

    fn carregar_equipados(&self) {
        let v = ler_json(&self.dados.join("equipados.json")).unwrap_or(Value::Null);
        let mut it = self.itens.lock().unwrap();
        if let Some(o) = v.as_object() {
            for (k, t) in o {
                if let Some(i) = t.as_str().and_then(itens::ler) {
                    it.equipados.insert(k.clone(), (t.as_str().unwrap().to_string(), i));
                }
            }
        }
    }

    fn salvar_equipados(&self) {
        let it = self.itens.lock().unwrap();
        let m: Map<String, Value> = it.equipados.iter().map(|(k, v)| (k.clone(), json!(v.0))).collect();
        escrever_atomico(&self.dados.join("equipados.json"), serde_json::to_string_pretty(&Value::Object(m)).unwrap().as_bytes());
    }

    /// Ctrl+Shift+E: o último item copiado vira o equipado no espaço dele.
    fn equipar_ultimo(&self) -> Option<(String, String)> {
        let (txt, item) = {
            let it = self.itens.lock().unwrap();
            let u = it.ultimo.as_ref()?;
            (u.0.clone(), u.1.clone())
        };
        let ctx = self.contexto();
        let eq = self.equipados();
        let pesos = self.itens.lock().unwrap().pesos.clone();
        let alvo = itens::espaco_alvo(&item, &eq, &pesos, &ctx);
        self.itens.lock().unwrap().equipados.insert(alvo.clone(), (txt, item.clone()));
        self.salvar_equipados();
        Some((alvo, item.nome))
    }

    fn itens_estado(&self) -> Value {
        let it = self.itens.lock().unwrap();
        let eq: Map<String, Value> = it.equipados.iter().map(|(k, v)| (k.clone(), json!(v.1))).collect();
        json!({
            "equipados": eq,
            "ultimo": it.ultimo.as_ref().map(|u| json!({"item": u.1, "resultado": u.2})),
            "pesos": it.pesos_json,
            "etapa": it.etapa,
            "espacos": itens::ESPACOS.iter().map(|e| json!({"id": e, "nome": itens::nome_espaco(e)})).collect::<Vec<_>>(),
        })
    }

    // ------------------------------------------------------------ sessão
    fn sessao_area(&self, ev: &Value, inicial: bool) {
        let mut s = self.sessao.lock().unwrap();
        let agora = agora_ms();
        let ini = if inicial { s_ini(&s) } else { agora };
        if let Some(v) = s["visitas"].as_array_mut() {
            if let Some(u) = v.last_mut() {
                if u["area"] == ev["area"] && u["fim"].is_null() {
                    return;
                }
                if u["fim"].is_null() {
                    u["fim"] = json!(agora);
                }
            }
            v.push(json!({"area": ev["area"], "codigo": ev["codigo"], "ato": ev["ato"], "ini": ini, "fim": null}));
        }
    }
}

fn s_ini(s: &Value) -> u64 {
    s["inicio"].as_u64().unwrap_or_else(agora_ms)
}

fn sessao_nova() -> Value {
    json!({"inicio": agora_ms(), "personagem": null, "classe": null, "nivel": null, "mortes": [], "visitas": []})
}

/// Caminhos comuns do Client.txt (só verifica se existem; não lê nada).
fn sugestoes_log() -> Vec<String> {
    let mut c: Vec<PathBuf> = vec![
        r"C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2\logs\Client.txt".into(),
        r"C:\Program Files\Grinding Gear Games\Path of Exile 2\logs\Client.txt".into(),
        r"C:\Program Files\Epic Games\PathOfExile2\logs\Client.txt".into(),
    ];
    for d in b'C'..=b'H' {
        let d = d as char;
        for base in [
            r"Program Files (x86)\Steam",
            r"Program Files\Steam",
            "SteamLibrary",
            "Steam",
            r"Games\Steam",
            r"Games\SteamLibrary",
        ] {
            c.push(format!(r"{d}:\{base}\steamapps\common\Path of Exile 2\logs\Client.txt").into());
        }
        c.push(format!(r"{d}:\Games\Path of Exile 2\logs\Client.txt").into());
    }
    c.into_iter()
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

// ---------------------------------------------------------------------------
// Janela: modos completo/overlay, geometria e opacidade
// ---------------------------------------------------------------------------

fn janela(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("main").expect("janela principal")
}

fn hwnd(w: &WebviewWindow) -> isize {
    #[cfg(windows)]
    {
        w.hwnd().map(|h| h.0 as isize).unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        let _ = w;
        0
    }
}

fn geometria(w: &WebviewWindow) -> Option<Value> {
    if w.is_minimized().unwrap_or(false) || w.is_maximized().unwrap_or(false) {
        return None;
    }
    let p = w.outer_position().ok()?;
    let s = w.inner_size().ok()?;
    Some(json!({"x": p.x, "y": p.y, "w": s.width, "h": s.height}))
}

fn guardar_geometria(app: &AppHandle) {
    let core = app.state::<Arc<Core>>();
    let w = janela(app);
    if !winutil::visivel(hwnd(&w)) {
        return;
    }
    let modo = core.modo.lock().unwrap().clone();
    if let Some(g) = geometria(&w) {
        core.set_cfg(&format!("geo_{modo}"), g);
    }
}

fn aplicar_geometria(app: &AppHandle, w: &WebviewWindow, g: &Value, padrao: (u32, u32)) {
    let (x, y, larg, alt) = (g["x"].as_i64(), g["y"].as_i64(), g["w"].as_u64(), g["h"].as_u64());
    let larg = larg.unwrap_or(padrao.0 as u64).max(220) as u32;
    let alt = alt.unwrap_or(padrao.1 as u64).max(140) as u32;
    let _ = w.set_size(PhysicalSize::new(larg, alt));
    // só reposiciona se o ponto cair em algum monitor (evita janela "perdida")
    if let (Some(x), Some(y)) = (x, y) {
        let dentro = app.available_monitors().unwrap_or_default().iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            x + 40 >= p.x as i64
                && y >= p.y as i64 - 10
                && x + 40 < p.x as i64 + s.width as i64
                && y + 20 < p.y as i64 + s.height as i64
        });
        if dentro {
            let _ = w.set_position(PhysicalPosition::new(x as i32, y as i32));
            return;
        }
    }
    if padrao.0 < 600 {
        // overlay padrão: canto superior direito do monitor principal
        if let Ok(Some(m)) = app.primary_monitor() {
            let x = m.position().x + m.size().width as i32 - larg as i32 - 24;
            let _ = w.set_position(PhysicalPosition::new(x, m.position().y + 120));
        }
    } else {
        let _ = w.center();
    }
}

fn aplicar_modo(app: &AppHandle, modo: &str, salvar_atual: bool) {
    let core = app.state::<Arc<Core>>();
    let w = janela(app);
    if salvar_atual {
        guardar_geometria(app);
    }
    let modo = if modo == "overlay" { "overlay" } else { "completo" };
    *core.modo.lock().unwrap() = modo.to_string();
    core.set_cfg("modo", json!(modo));
    let h = hwnd(&w);
    if modo == "overlay" {
        let _ = w.set_decorations(false);
        let _ = w.set_always_on_top(true);
        let _ = w.set_min_size(Some(PhysicalSize::new(220u32, 140u32)));
        aplicar_geometria(app, &w, &core.cfg("geo_overlay"), (380, 460));
        winutil::opacidade(h, 1.0); // a transparência agora é só do fundo (CSS)
        winutil::sem_ativacao(h, true);
    } else {
        winutil::opacidade(h, 1.0);
        winutil::sem_ativacao(h, false);
        let _ = w.set_always_on_top(false);
        let _ = w.set_decorations(true);
        let _ = w.set_min_size(Some(PhysicalSize::new(480u32, 360u32)));
        aplicar_geometria(app, &w, &core.cfg("geo_completo"), (980, 820));
    }
    core.salvar_config();
    let _ = app.emit("modo", modo);
}

fn mostrar(app: &AppHandle) {
    let core = app.state::<Arc<Core>>();
    let w = janela(app);
    let h = hwnd(&w);
    memoria_baixa(app, false);
    if *core.modo.lock().unwrap() == "overlay" {
        winutil::mostrar(h, false); // não rouba o foco do jogo
        winutil::sem_ativacao(h, true);
    } else {
        let _ = w.unminimize();
        winutil::mostrar(h, true);
        let _ = w.set_focus();
    }
}

fn esconder_janela(app: &AppHandle) {
    guardar_geometria(app);
    winutil::esconder(hwnd(&janela(app)));
    memoria_baixa(app, true);
}

/// Escondido, o WebView2 pode liberar memória (nível "Low"); ao mostrar volta ao normal.
fn memoria_baixa(app: &AppHandle, baixa: bool) {
    #[cfg(windows)]
    {
        let _ = janela(app).with_webview(move |wv| unsafe {
            use webview2_com::Microsoft::Web::WebView2::Win32::*;
            use windows::core::Interface;
            if let Ok(core) = wv.controller().CoreWebView2() {
                if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                    let _ = c19.SetMemoryUsageTargetLevel(if baixa {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    });
                }
            }
        });
    }
    #[cfg(not(windows))]
    let _ = (app, baixa);
}

fn alternar_visivel(app: &AppHandle) {
    if winutil::visivel(hwnd(&janela(app))) {
        esconder_janela(app);
    } else {
        mostrar(app);
    }
}

fn alternar_modo_atual(app: &AppHandle) {
    let core = app.state::<Arc<Core>>();
    let atual = core.modo.lock().unwrap().clone();
    let novo = if atual == "overlay" { "completo" } else { "overlay" };
    aplicar_modo(app, novo, true);
    mostrar(app);
}

// ---------------------------------------------------------------------------
// Log do jogo
// ---------------------------------------------------------------------------

fn iniciar_log(app: &AppHandle, caminho: &str) {
    let core = app.state::<Arc<Core>>().inner().clone();
    *core.log.lock().unwrap() = None; // para o anterior
    *core.log_info.lock().unwrap() = Value::Null;
    if caminho.is_empty() {
        return;
    }
    // personagens do log (só as linhas de nível dos últimos 4 MB, uma vez)
    *core.personagens.lock().unwrap() = logwatch::personagens(&PathBuf::from(caminho), 4 * 1024 * 1024);
    let ev = core.sincronizar_ativo();
    let _ = app.emit("nivel", ev);
    let _ = app.emit("personagens", core.personagens_estado());
    let (a1, a2, c1, c2) = (app.clone(), app.clone(), core.clone(), core.clone());
    let cam = caminho.to_string();
    let h = logwatch::iniciar(
        PathBuf::from(caminho),
        move |ev, inicial| {
            match ev {
                logwatch::Evento::Area(mut v) => {
                    if c1.resolver_area(&mut v) {
                        let _ = a1.emit("codigos", c1.codigos_estado());
                    }
                    c1.falas_visita.lock().unwrap().clear();
                    c1.sessao_area(&v, inicial);
                    v["inicial"] = json!(inicial);
                    *c1.area.lock().unwrap() = v.clone();
                    let _ = a1.emit("area", v);
                    if c1.aplicar_etapa() {
                        let _ = a1.emit("itens", c1.itens_estado());
                    }
                }
                logwatch::Evento::Nivel { nome, classe, nivel } => {
                    if let Some(ev) = c1.subiu_nivel(nome, classe, nivel, inicial) {
                        let _ = a1.emit("nivel", ev);
                        if c1.aplicar_etapa() {
                            let _ = a1.emit("itens", c1.itens_estado());
                        }
                    }
                    let _ = a1.emit("personagens", c1.personagens_estado());
                }
                logwatch::Evento::Fala { npc, .. } => {
                    if !inicial {
                        if let Some((k, prog)) = c1.npc_falou(&npc) {
                            let _ = a1.emit("progresso-externo", prog);
                            let _ = a1.emit("auto", json!({"chave": k, "npc": npc}));
                        }
                    }
                    return;
                }
                logwatch::Evento::Morte { nome } => {
                    // só as mortes do personagem acompanhado
                    if inicial || c1.ativo().map_or(true, |a| !a.eq_ignore_ascii_case(&nome)) {
                        return;
                    }
                    let area = c1.area.lock().unwrap()["area"].clone();
                    if let Some(m) = c1.sessao.lock().unwrap()["mortes"].as_array_mut() {
                        m.push(json!({"area": area, "t": agora_ms()}));
                    }
                }
            }
            let _ = a1.emit("sessao", c1.sessao.lock().unwrap().clone());
        },
        move |info: &logwatch::Info| {
            let mut v = json!({
                "msg": info.msg, "ok": info.ok, "caminho": cam, "modificado": info.modificado,
                "ultima_linha": info.ultima_linha, "parado": info.parado,
            });
            if info.parado {
                v["sugestoes"] = json!(sugestoes_log_info().into_iter().filter(|x| x["caminho"] != cam.as_str()).collect::<Vec<_>>());
            }
            *c2.log_info.lock().unwrap() = v.clone();
            let _ = a2.emit("log-status", v);
        },
        jogo_aberto,
    );
    *core.log.lock().unwrap() = Some(h);
}

/// PoE 2 aberto? (só usado quando o Client.txt está parado há 2 min)
fn jogo_aberto() -> bool {
    if std::env::var_os("POE2BUILD_FINGIR_JOGO").is_some() {
        return true; // só para testar o aviso de arquivo parado sem o jogo
    }
    #[cfg(windows)]
    return ocr::janela_jogo().is_some();
    #[cfg(not(windows))]
    false
}

/// Outros Client.txt do PC (Steam e versão independente), o mais recente primeiro.
fn sugestoes_log_info() -> Vec<Value> {
    let mut v: Vec<Value> = sugestoes_log().into_iter().map(|c| {
        let m = fs::metadata(&c).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
        json!({"caminho": c, "modificado": m})
    }).collect();
    v.sort_by(|a, b| b["modificado"].as_u64().cmp(&a["modificado"].as_u64()));
    v
}

#[tauri::command]
fn escolher_personagem(app: AppHandle, core: C, nome: Option<String>) -> Value {
    core.set_cfg("personagem", json!(nome.unwrap_or_default()));
    core.salvar_config();
    let ev = core.sincronizar_ativo();
    let _ = app.emit("nivel", ev);
    let _ = app.emit("sessao", core.sessao.lock().unwrap().clone());
    core.personagens_estado()
}

// ---------------------------------------------------------------------------
// Comandos chamados pela interface
// ---------------------------------------------------------------------------

type C<'a> = State<'a, Arc<Core>>;

#[tauri::command]
fn estado_inicial(core: C) -> Value {
    core.estado(true)
}

#[tauri::command]
fn carregar_build(core: C, id: String) -> Result<String, String> {
    core.carregar_build(&id)
}

#[tauri::command]
fn salvar_progresso(app: AppHandle, core: C, valor: Value) {
    core.salvar_progresso(&valor);
    if core.aplicar_etapa() {
        let _ = app.emit("itens", core.itens_estado()); // ato marcado à mão mudou a etapa
    }
}

/// Troca o idioma do app na hora (seta de itens, avisos e mensagens que vêm do Rust).
#[tauri::command]
fn definir_idioma(core: C, modo: String) -> Value {
    i18n::definir(&modo);
    core.set_cfg("idioma", json!(modo));
    core.salvar_config();
    // o último item avaliado (seta e tela de equipamento) passa a sair no idioma novo
    let txt = core.itens.lock().unwrap().ultimo.as_ref().map(|u| u.0.clone());
    if let Some(t) = txt {
        core.avaliar_texto(&t);
    }
    core.itens_estado()
}

/// A seta de itens segue os controles "Fundo" e "Texto e ícones" do overlay.
#[cfg(windows)]
fn aparencia_seta(core: &Core) {
    let n = |k: &str, p: u64| core.cfg(k).as_u64().unwrap_or(p).min(100) as u8;
    // sem "Fundo transparente", a seta fica sólida como o overlay
    clip::aparencia(if core.transparente { n("ov_fundo", 88) } else { 100 }, n("ov_texto", 100));
}

#[tauri::command]
fn salvar_config(core: C, patch: Map<String, Value>) {
    for (k, v) in patch {
        if k == "idioma" {
            i18n::definir(v.as_str().unwrap_or("misto"));
        }
        if k == "itens_ativo" {
            #[cfg(windows)]
            clip::ATIVO.store(v.as_bool().unwrap_or(true), std::sync::atomic::Ordering::Relaxed);
        }
        let ov = k.starts_with("ov_");
        if !k.starts_with("geo_") && k != "pesos_usuario" && !k.starts_with("atalho_") {
            core.set_cfg(&k, v);
        }
        #[cfg(windows)]
        if ov {
            aparencia_seta(&core);
        }
        let _ = ov;
    }
    core.salvar_config();
    core.aplicar_etapa(); // o nível manual pode trocar a etapa de um .build
}

#[tauri::command]
fn definir_log(app: AppHandle, core: C, caminho: String) {
    core.set_cfg("client_txt", if caminho.is_empty() { Value::Null } else { json!(caminho) });
    core.salvar_config();
    iniciar_log(&app, &caminho);
}

#[tauri::command]
async fn escolher_log(app: AppHandle) -> Option<String> {
    let f = app
        .dialog()
        .file()
        .set_title(i18n::tr("aviso.escolha_log"))
        .add_filter("Client.txt", &["txt"])
        .blocking_pick_file()?;
    let p = f.into_path().ok()?.to_string_lossy().into_owned();
    let core = app.state::<Arc<Core>>();
    core.set_cfg("client_txt", json!(p));
    core.salvar_config();
    iniciar_log(&app, &p);
    Some(p)
}

/// ⚙ → Builds → "Importar .build": escolhe um ou mais arquivos exportados da Mobalytics.
#[tauri::command]
async fn importar_build(app: AppHandle) -> Result<Value, String> {
    let Some(arqs) = app
        .dialog()
        .file()
        .set_title(i18n::tr("aviso.escolha_build"))
        .add_filter("Mobalytics .build", &["build"])
        .blocking_pick_files()
    else {
        return Ok(Value::Null);
    };
    let caminhos: Vec<String> = arqs.into_iter().filter_map(|f| f.into_path().ok()).map(|p| p.to_string_lossy().into_owned()).collect();
    let core = app.state::<Arc<Core>>();
    core.importar(&caminhos)
}

/// Mesmo que importar_build, com os caminhos já escolhidos (usado pelos testes).
#[tauri::command]
fn importar_arquivos(core: C, caminhos: Vec<String>) -> Result<Value, String> {
    core.importar(&caminhos)
}

impl Core {
    fn importar(&self, caminhos: &[String]) -> Result<Value, String> {
        let mut arqs = Vec::new();
        for c in caminhos {
            let txt = fs::read_to_string(c).map_err(|e| format!("{c}: {e}"))?;
            arqs.push((Path::new(c).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), txt));
        }
        let existentes: Vec<Value> = self.listar_builds().iter().filter_map(|b| ler_json(Path::new(b["arquivo"].as_str()?))).collect();
        let (builds, resumo) = etapas::importar(&arqs, &existentes, &etapas::tabela())?;
        let pasta = self.dados.join("builds");
        let _ = fs::create_dir_all(&pasta);
        for b in &builds {
            let id = b["id"].as_str().unwrap_or("importada");
            escrever_atomico(&pasta.join(format!("{id}.json")), serde_json::to_string_pretty(b).unwrap().as_bytes());
        }
        Ok(resumo)
    }
}

#[tauri::command]
fn definir_modo(app: AppHandle, modo: String) {
    aplicar_modo(&app, &modo, true);
    mostrar(&app);
}

/// Troca um atalho (tecla = None volta ao padrão). Globais são registrados de novo na hora;
/// se o Windows recusar (outro programa usa), volta ao anterior.
#[tauri::command]
fn definir_atalho(app: AppHandle, core: C, chave: String, tecla: Option<String>) -> Value {
    let global = ATALHOS_GLOBAIS.iter().any(|(k, _)| *k == chave);
    if !global && !ATALHOS_APP.contains(&chave.as_str()) {
        return json!({"ok": false, "erro": "desconhecido"});
    }
    let tecla = tecla.unwrap_or_else(|| config_padrao()[&chave].as_str().unwrap_or("").to_string());
    let anterior = core.cfg(&chave);
    if global {
        let conferido = conferir_atalho(&core.config.lock().unwrap(), &chave, &tecla); // solta a trava antes de registrar
        if let Err(e) = conferido {
            registrar_atalhos(&app); // volta a valer o que estava (a gravação pausa os atalhos)
            return json!({"ok": false, "erro": e});
        }
    }
    core.set_cfg(&chave, json!(tecla));
    if global {
        let erros = registrar_atalhos(&app);
        if let Some(e) = erros.iter().find(|(k, _)| *k == chave) {
            core.set_cfg(&chave, anterior);
            registrar_atalhos(&app);
            return json!({"ok": false, "erro": "ocupado", "detalhe": e.1, "config": core.config.lock().unwrap().clone()});
        }
    }
    core.salvar_config();
    json!({"ok": true, "config": core.config.lock().unwrap().clone()})
}

/// "Reiniciar agora" (para aplicar "Fundo transparente"): salva tudo e abre o app de novo.
#[tauri::command]
fn reiniciar(app: AppHandle) {
    guardar_geometria(&app);
    app.state::<Arc<Core>>().salvar_config();
    app.restart();
}

/// Enquanto o usuário aperta a tecla nova, os atalhos globais ficam desligados
/// (senão o Windows entregaria a tecla ao atalho antigo, e não à janela).
#[tauri::command]
fn pausar_atalhos(app: AppHandle, pausar: bool) {
    if pausar {
        let _ = app.global_shortcut().unregister_all();
        app.state::<Arc<Core>>().atalhos.lock().unwrap().clear();
    } else {
        registrar_atalhos(&app);
    }
}

#[tauri::command]
fn esconder(app: AppHandle) {
    esconder_janela(&app);
}

#[tauri::command]
fn abrir_pasta_builds(core: C) {
    let p = core.dados.join("builds");
    let _ = fs::create_dir_all(&p);
    let _ = std::process::Command::new("explorer").arg(p).spawn();
}

#[tauri::command]
fn servidor(app: AppHandle, core: C, ligar: bool) -> Result<Option<String>, String> {
    let mut s = core.servidor.lock().unwrap();
    *s = None;
    if !ligar {
        return Ok(None);
    }
    if core.cfg("modo_jogo").as_bool().unwrap_or(false) {
        return Err(i18n::tr("aviso.celular_modo_jogo"));
    }
    let porta = core.cfg("porta_celular").as_u64().unwrap_or(8765) as u16;
    let h = server::iniciar(app.clone(), core.inner().clone(), porta).map_err(|e| e.to_string())?;
    let url = h.url.clone();
    *s = Some(h);
    Ok(Some(url))
}

#[tauri::command]
fn definir_build(app: AppHandle, core: C, id: String) -> Value {
    core.definir_build(&id);
    reavaliar_area(&app, &core);
    core.itens_estado()
}

/// Depois de trocar de build ou associar um código: refaz a área atual e avisa a interface.
fn reavaliar_area(app: &AppHandle, core: &Core) {
    let mut v = core.area.lock().unwrap().clone();
    if v.is_object() {
        core.resolver_area(&mut v);
        *core.area.lock().unwrap() = v.clone();
        let _ = app.emit("area", v);
    }
    let _ = app.emit("codigos", core.codigos_estado());
}

#[tauri::command]
fn associar_codigo(app: AppHandle, core: C, codigo: String, ato: u64, area: String) {
    codigos::associar(&mut core.aprendidos.lock().unwrap(), &codigo, ato, &area);
    core.salvar_aprendidos();
    reavaliar_area(&app, &core);
}

#[tauri::command]
fn ignorar_codigo(app: AppHandle, core: C, codigo: String) {
    codigos::ignorar(&mut core.aprendidos.lock().unwrap(), &codigo);
    core.salvar_aprendidos();
    let _ = app.emit("codigos", core.codigos_estado());
}

/// Texto para colar no JSON da build: o "codigos" completo de cada ato.
#[tauri::command]
fn exportar_codigos(core: C) -> String {
    let b = core.build_json.lock().unwrap();
    let apr = core.aprendidos.lock().unwrap();
    let e = codigos::exportar(&b, &apr);
    let mut out = String::new();
    for (ato, v) in e.as_object().into_iter().flatten() {
        let mut ks: Vec<(&String, &Value)> = v["codigos"].as_object().into_iter().flatten().collect();
        ks.sort_by_key(|(k, _)| codigos::ordem_codigo(k));
        let linhas: Vec<String> = ks.iter().map(|(k, a)| format!("  {}: {}", Value::from(k.as_str()), a)).collect();
        out.push_str(&format!("// {}: {}\n\"codigos\": {{\n{}\n}},\n\n", ato, i18n::tr("codmsg.exp_troque"), linhas.join(",\n")));
    }
    if out.is_empty() {
        out.push_str(&format!("// {}\n", i18n::tr("codmsg.exp_nenhum")));
    }
    out
}

/// Pesos editados na interface (null = voltar aos da build).
#[tauri::command]
fn salvar_pesos(core: C, id: String, pesos: Value) -> Value {
    let mut pesos = pesos;
    etapas::limpar_etapa(&mut pesos);
    {
        let mut c = core.config.lock().unwrap();
        if !c["pesos_usuario"].is_object() {
            c["pesos_usuario"] = json!({});
        }
        if pesos.is_null() {
            if let Some(o) = c["pesos_usuario"].as_object_mut() {
                o.remove(&id);
            }
        } else {
            c["pesos_usuario"][&id] = pesos;
        }
    }
    core.salvar_config();
    core.definir_build(&id);
    core.itens_estado()
}

#[tauri::command]
fn itens_estado(core: C) -> Value {
    core.itens_estado()
}

/// Avalia um texto de item colado na interface (teste sem o jogo).
#[tauri::command]
fn avaliar_item(core: C, texto: String) -> Result<Value, String> {
    let (_, r) = core.avaliar_texto(&texto).ok_or_else(|| i18n::tr("seta.nao_item"))?;
    mostrar_seta(&core, &r);
    Ok(core.itens_estado())
}

#[tauri::command]
fn equipar_ultimo(app: AppHandle, core: C) -> Value {
    equipar(&app, &core);
    core.itens_estado()
}

#[tauri::command]
fn remover_equipado(core: C, espaco: String) -> Value {
    core.itens.lock().unwrap().equipados.remove(&espaco);
    core.salvar_equipados();
    core.itens_estado()
}

#[tauri::command]
fn ler_tela_agora(app: AppHandle) {
    ler_tela(&app);
}

#[tauri::command]
fn definir_modo_jogo(app: AppHandle, core: C, ligado: bool) {
    core.set_cfg("modo_jogo", json!(ligado));
    core.salvar_config();
    if ligado {
        *core.servidor.lock().unwrap() = None; // pausa o servidor do celular
    }
    aplicar_paineis(&core);
    let _ = app.emit("modo-jogo", ligado);
}

// ---------------------------------------------------------------- abas automáticas

/// Liga/desliga a escuta das teclas dos painéis conforme o ⚙ e o Modo jogo.
fn aplicar_paineis(core: &Core) {
    let p = core.cfg("paineis");
    let pausado = core.cfg("modo_jogo").as_bool().unwrap_or(false) && p["pausar_modo_jogo"].as_bool().unwrap_or(false);
    let ligado = p["ligado"].as_bool().unwrap_or(true) && !pausado;
    #[cfg(windows)]
    paineis::configurar(ligado, paineis::Ajustes::de_json(&p));
    let _ = ligado;
}

/// Muda ligado / pausar_modo_jogo / teclas (as chaves que vierem).
#[tauri::command]
fn paineis_ajustar(core: C, patch: Map<String, Value>) -> Value {
    let mut p = core.cfg("paineis");
    if !p.is_object() {
        p = json!({});
    }
    for (k, v) in patch {
        if k == "teclas" {
            for (pn, vk) in v.as_object().into_iter().flatten() {
                p["teclas"][pn] = vk.clone();
            }
        } else if k != "refs" {
            p[&k] = v;
        }
    }
    core.set_cfg("paineis", p.clone());
    core.salvar_config();
    aplicar_paineis(&core);
    p
}

#[tauri::command]
fn calibrar_painel(painel: String) {
    #[cfg(windows)]
    paineis::calibrar(&painel);
    let _ = painel;
}

#[tauri::command]
fn cancelar_calibracao() {
    #[cfg(windows)]
    paineis::cancelar_calibracao();
}

#[tauri::command]
fn apagar_calibracao(core: C, painel: String) -> Value {
    let mut p = core.cfg("paineis");
    if let Some(r) = p["refs"].as_object_mut() {
        r.remove(&painel);
    }
    core.set_cfg("paineis", p.clone());
    core.salvar_config();
    aplicar_paineis(&core);
    p
}

#[tauri::command]
fn inventario_resumo(core: C) -> Value {
    let b = core.build_json.lock().unwrap().clone();
    let pesos = core.itens.lock().unwrap().pesos.clone();
    abas::inventario(&b, &pesos, &core.equipados(), &core.contexto())
}

/// Recompensas permanentes; `checks` vem da tela (mais novo que o progresso.json salvo).
#[tauri::command]
fn recompensas(core: C, checks: Option<Vec<String>>) -> Value {
    match checks {
        Some(c) => abas::recompensas(&core.build_json.lock().unwrap().clone(), &c.into_iter().collect()),
        None => core.recompensas(),
    }
}

#[tauri::command]
fn gemas_plano(core: C, pegas: Vec<String>) -> Value {
    let b = core.build_json.lock().unwrap().clone();
    abas::plano_gemas(&b, core.contexto().nivel as u64, &pegas.into_iter().collect())
}

#[tauri::command]
fn reiniciar_sessao(core: C) -> Value {
    let mut s = core.sessao.lock().unwrap();
    let area = core.area.lock().unwrap().clone();
    let (p, c, n) = (s["personagem"].clone(), s["classe"].clone(), s["nivel"].clone());
    *s = sessao_nova();
    s["personagem"] = p;
    s["classe"] = c;
    s["nivel"] = n;
    if area.is_object() {
        s["visitas"] = json!([{"area": area["area"], "codigo": area["codigo"], "ato": area["ato"], "ini": agora_ms(), "fim": null}]);
    }
    s.clone()
}

// ---------------------------------------------------------------------------
// Seta do item e leitura de tela
// ---------------------------------------------------------------------------

fn mostrar_seta(core: &Core, r: &itens::Resultado) {
    #[cfg(windows)]
    {
        let seg = core.cfg("seta_seg").as_f64().unwrap_or(4.0).clamp(1.0, 30.0);
        clip::mostrar(
            clip::Conteudo { simbolo: r.simbolo.clone(), cor: r.cor.clone(), titulo: r.titulo.clone(), linhas: r.linhas.clone() },
            std::time::Duration::from_millis((seg * 1000.0) as u64),
        );
    }
    #[cfg(not(windows))]
    let _ = (core, r);
}

fn equipar(app: &AppHandle, core: &Core) {
    let r = match core.equipar_ultimo() {
        Some((esp, nome)) => itens::Resultado {
            simbolo: "✓".into(),
            cor: "verde".into(),
            titulo: i18n::trf("seta.equipado", &[("espaco", &itens::nome_espaco(&esp))]),
            linhas: vec![nome],
            pct: 0.0,
            espaco: esp,
        },
        None => itens::Resultado {
            simbolo: "?".into(),
            cor: "cinza".into(),
            titulo: i18n::tr("seta.copie"),
            linhas: vec![],
            pct: 0.0,
            espaco: String::new(),
        },
    };
    mostrar_seta(core, &r);
    let _ = app.emit("itens", core.itens_estado());
}

fn ler_tela(app: &AppHandle) {
    let core = app.state::<Arc<Core>>().inner().clone();
    if core.cfg("modo_jogo").as_bool().unwrap_or(false) {
        let _ = app.emit("ocr", json!({"erro": i18n::tr("ocrmsg.modo_jogo")}));
        return;
    }
    #[cfg(windows)]
    {
        let app = app.clone();
        let nossa = hwnd(&janela(&app));
        std::thread::spawn(move || {
            let _ = app.emit("ocr", json!({"lendo": true}));
            let res = (|| -> Result<Vec<String>, String> {
                let jogo = ocr::janela_jogo().ok_or_else(|| i18n::tr("ocrmsg.sem_janela"))?;
                // esconde o overlay por um instante para ele não sair no print
                let visivel = winutil::visivel(nossa);
                if visivel {
                    winutil::esconder(nossa);
                    std::thread::sleep(std::time::Duration::from_millis(180));
                }
                let cap = ocr::capturar(jogo);
                if visivel {
                    let overlay = *core.modo.lock().unwrap() == "overlay";
                    winutil::mostrar(nossa, false);
                    if overlay {
                        winutil::sem_ativacao(nossa, true);
                    }
                }
                let (buf, w, h) = cap?;
                ocr::ocr(buf, w, h)
            })();
            let _ = app.emit("ocr", match res {
                Ok(l) => json!({"linhas": l}),
                Err(e) => json!({"erro": e}),
            });
        });
    }
}

// ---------------------------------------------------------------------------

/// (Re)registra os atalhos globais. Devolve (chave, mensagem) dos que falharam.
fn registrar_atalhos(app: &AppHandle) -> Vec<(&'static str, String)> {
    let core = app.state::<Arc<Core>>();
    let _ = app.global_shortcut().unregister_all();
    let mut lista = Vec::new();
    let mut erros = Vec::new();
    for (chave, acao) in ATALHOS_GLOBAIS {
        let txt = core.cfg(chave).as_str().unwrap_or("").to_string();
        match Shortcut::from_str(&txt) {
            Ok(sc) => match app.global_shortcut().register(sc) {
                Ok(_) => lista.push((sc, acao)),
                Err(e) => erros.push((chave, i18n::trf("aviso.atalho_ocupado", &[("tecla", &txt), ("e", &e)]))),
            },
            Err(_) => erros.push((chave, i18n::trf("aviso.atalho_invalido", &[("tecla", &txt)]))),
        }
    }
    *core.atalhos.lock().unwrap() = lista;
    erros
}

fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, sc, ev| {
                    if ev.state() != ShortcutState::Pressed {
                        return;
                    }
                    let acao = {
                        let core = app.state::<Arc<Core>>();
                        let l = core.atalhos.lock().unwrap();
                        l.iter().find(|(s, _)| s == sc).map(|(_, a)| *a)
                    };
                    match acao {
                        Some("mostrar") => alternar_visivel(app),
                        Some("modo") => alternar_modo_atual(app),
                        Some("equipar") => equipar(app, &app.state::<Arc<Core>>()),
                        #[cfg(windows)]
                        Some("fixar") => clip::fixar(),
                        #[cfg(windows)]
                        Some("fechar") => clip::fechar(),
                        Some("ler_tela") => ler_tela(app),
                        _ => {}
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("icons", |ctx, req| {
            let core = ctx.app_handle().state::<Arc<Core>>();
            let nome = req.uri().path().trim_start_matches('/').to_string();
            match core.icone(&nome) {
                Some(b) => Response::builder()
                    .header("Content-Type", "image/webp")
                    .header("Cache-Control", "max-age=31536000")
                    .header("Access-Control-Allow-Origin", "*")
                    .body(Cow::Owned(b))
                    .unwrap(),
                None => Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(Cow::Borrowed(&[][..]))
                    .unwrap(),
            }
        })
        .setup(|app| {
            let h = app.handle().clone();
            // POE2BUILD_DADOS: pasta de dados separada (testes sem mexer nos dados de quem usa o app)
            let dados = match std::env::var_os("POE2BUILD_DADOS") {
                Some(p) => PathBuf::from(p),
                None => app.path().app_data_dir()?,
            };
            fs::create_dir_all(dados.join("builds"))?;
            fs::create_dir_all(dados.join("icons"))?;
            let mut recursos = Vec::new();
            if let Ok(r) = app.path().resource_dir() {
                recursos.push(r);
            }
            if cfg!(debug_assertions) {
                // em desenvolvimento, usa as pastas do projeto
                let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
                recursos.insert(0, raiz.join("assets"));
                recursos.insert(0, raiz);
            }
            let mut config = config_padrao();
            if let Some(Value::Object(salvo)) = ler_json(&dados.join("config.json")) {
                for (k, v) in salvo {
                    config[&k] = v;
                }
            }
            migrar_config(&mut config);
            i18n::definir(config["idioma"].as_str().unwrap_or("misto"));
            let modo = config["modo"].as_str().unwrap_or("completo").to_string();
            let log = config["client_txt"].as_str().unwrap_or("").to_string();
            let transparente = config["ov_transparente"].as_bool().unwrap_or(true);
            criar_janela(app, transparente)?;
            let core = Arc::new(Core {
                dados,
                recursos,
                config: Mutex::new(config),
                area: Mutex::new(Value::Null),
                modo: Mutex::new(modo.clone()),
                log: Mutex::new(None),
                servidor: Mutex::new(None),
                atalhos: Mutex::new(Vec::new()),
                avisos: Mutex::new(Vec::new()),
                sessao: Mutex::new(sessao_nova()),
                itens: Mutex::new(Itens::default()),
                build_json: Mutex::new(Value::Null),
                aprendidos: Mutex::new(codigos::vazio()),
                falas_visita: Mutex::new(Default::default()),
                personagens: Mutex::new(Vec::new()),
                log_info: Mutex::new(Value::Null),
                transparente,
            });
            *core.aprendidos.lock().unwrap() = codigos::normalizar(ler_json(&core.dados.join("aprendidos.json")).unwrap_or(Value::Null));
            core.carregar_equipados();
            if let Some(b) = core.cfg("build").as_str() {
                core.definir_build(b);
            }
            #[cfg(windows)]
            {
                clip::ATIVO.store(core.cfg("itens_ativo").as_bool().unwrap_or(true), std::sync::atomic::Ordering::Relaxed);
                let (a, c) = (h.clone(), core.clone());
                clip::iniciar(move |txt| {
                    if let Some((_, r)) = c.avaliar_texto(&txt) {
                        mostrar_seta(&c, &r);
                        let _ = a.emit("itens", c.itens_estado());
                    }
                });
            }
            #[cfg(windows)]
            {
                let (a, c) = (h.clone(), core.clone());
                paineis::iniciar(move |av| match av {
                    paineis::Aviso::Painel(p) => {
                        let _ = a.emit("painel", json!({ "painel": p }));
                    }
                    paineis::Aviso::Calibracao { painel, etapa, ok, msg, refe } => {
                        if let Some(r) = refe {
                            let mut p = c.cfg("paineis");
                            if !p["refs"].is_object() {
                                p["refs"] = json!({});
                            }
                            p["refs"][&painel] = json!(r);
                            c.set_cfg("paineis", p);
                            c.salvar_config();
                        }
                        let _ = a.emit("calibracao", json!({ "painel": painel, "etapa": etapa, "ok": ok, "msg": msg, "paineis": c.cfg("paineis") }));
                    }
                });
            }
            aplicar_paineis(&core);
            app.manage(core);
            {
                let erros = registrar_atalhos(&h);
                let core = h.state::<Arc<Core>>();
                core.avisos.lock().unwrap().extend(erros.into_iter().map(|(_, e)| e));
                #[cfg(windows)]
                aparencia_seta(&core);
            }
            aplicar_modo(&h, &modo, false);
            let w = janela(&h);
            let _ = w.show();
            if modo == "overlay" {
                // o show() do Tauri regrava os estilos; reaplica a sem-ativação
                winutil::sem_ativacao(hwnd(&w), true);
            }
            if !log.is_empty() {
                iniciar_log(&h, &log);
            }
            Ok(())
        })
        .on_window_event(|w, ev| {
            if let WindowEvent::CloseRequested { .. } = ev {
                let app = w.app_handle();
                guardar_geometria(app);
                app.state::<Arc<Core>>().salvar_config();
            }
        })
        .invoke_handler(tauri::generate_handler![
            estado_inicial,
            carregar_build,
            associar_codigo,
            escolher_personagem,
            ignorar_codigo,
            exportar_codigos,
            salvar_progresso,
            salvar_config,
            definir_log,
            escolher_log,
            importar_build,
            importar_arquivos,
            definir_modo,
            definir_atalho,
            pausar_atalhos,
            reiniciar,
            esconder,
            abrir_pasta_builds,
            servidor,
            definir_build,
            definir_idioma,
            salvar_pesos,
            itens_estado,
            avaliar_item,
            equipar_ultimo,
            remover_equipado,
            ler_tela_agora,
            definir_modo_jogo,
            paineis_ajustar,
            calibrar_painel,
            cancelar_calibracao,
            apagar_calibracao,
            inventario_resumo,
            gemas_plano,
            recompensas,
            reiniciar_sessao
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o app");
}

#[cfg(test)]
mod testes_build {
    use super::{args_navegador, config_padrao, conferir_atalho, migrar_config, ATALHOS_GLOBAIS};
    use serde_json::{json, Value};
    use std::collections::HashSet;

    fn norm(s: &str) -> String {
        s.to_lowercase()
    }

    /// Confere o JSON da build que vai no instalador (esquema 1.1).
    #[test]
    fn build_shadow_adagas_valida() {
        let b: Value = serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).expect("JSON inválido");
        let atos = b["atos"].as_array().unwrap();
        assert_eq!(atos.len(), 6);
        for (i, ato) in atos.iter().enumerate() {
            assert_eq!(ato["id"], format!("ato{}", i + 1));
            let areas: HashSet<String> = ato["areas"].as_array().unwrap().iter().map(|a| norm(a.as_str().unwrap())).collect();
            let secoes = ato["secoes"].as_array().unwrap();
            let ids: Vec<&str> = secoes.iter().map(|s| s["id"].as_str().unwrap()).collect();
            assert!(ids.contains(&"rota") && ids.contains(&"permanentes"), "{} sem rota/permanentes", ato["id"]);
            assert_eq!(ids.len(), ids.iter().collect::<HashSet<_>>().len(), "seção repetida em {}", ato["id"]);
            for s in secoes {
                let itens = s["itens"].as_array().unwrap();
                assert!(!itens.is_empty(), "seção vazia {}/{}", ato["id"], s["id"]);
                if s["tipo"] == "checklist" {
                    let mut vistos = HashSet::new();
                    for it in itens {
                        let id = it["id"].as_str().unwrap();
                        assert!(vistos.insert(id), "id repetido {}/{}/{}", ato["id"], s["id"], id);
                        assert!(!crate::i18n::texto_pt(&it["texto"]).is_empty());
                        // nos atos 2–6 toda área de item também está na lista do ato (detecção)
                        if i > 0 {
                            for a in it["areas"].as_array().into_iter().flatten() {
                                assert!(areas.contains(&norm(a.as_str().unwrap())), "área {} fora de {}", a, ato["id"]);
                            }
                        }
                    }
                } else {
                    assert!(itens.iter().all(|t| !crate::i18n::texto_pt(t).is_empty()));
                }
            }
        }
        for m in b["metas_de_nivel"].as_array().unwrap() {
            let n = m["ato"].as_u64().unwrap() as usize;
            assert!(n >= 1 && n <= atos.len());
            let min: u32 = m["nivel_sugerido"].as_str().unwrap().split(['-', '–']).next().unwrap().parse().unwrap();
            assert!(min > 0 && min <= 100);
            assert!(atos[n - 1]["secoes"].as_array().unwrap().iter().any(|s| s["id"] == "meta"));
        }
        let f: Vec<&str> = b["faltando"].as_array().unwrap().iter().map(crate::i18n::texto_pt).collect();
        assert_eq!(f.len(), f.iter().collect::<HashSet<_>>().len(), "faltando com duplicado");
        assert!(f.iter().any(|x| x.contains("G1_15")) && f.iter().any(|x| x.contains("Pesos dos itens")));
        let txt = include_str!("../../builds/shadow-adagas.json");
        assert!(!txt.contains("Retreating Assault"), "correção de gema perdida");
        assert!(b["gemas"]["niveis"]["Retreat I"].is_u64());
    }

    /// Aprendizado de códigos com a build real e nomes em português como no log.
    #[test]
    fn aprende_codigos_com_a_build_real() {
        use crate::codigos::{self, Resultado::*};
        let b: Value = serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap();
        let mut a = codigos::vazio();
        let mut p = |c: &str, n: &str| codigos::processar(&b, &mut a, c, n).0;
        assert_eq!(p("G1_14", "As Muralhas da Mansão"), Conhecido(1, "The Manor Ramparts".into()));
        assert_eq!(p("G1_15", "Mansão de Ogham"), Conhecido(1, "Ogham Manor".into()));
        assert_eq!(p("G4_1", "Ilha da Família"), Aprendido(4, "Isle of Kin".into()));
        assert_eq!(p("G4_town", "Kingsmarch"), Aprendido(4, "Kingsmarch".into()));
        assert_eq!(p("G5_1", "Porto de Oriath"), Aprendido(5, "Oriath Harbour".into()));
        assert_eq!(p("G6_3", "Sonho de Asala"), Aprendido(6, "Asala's Dream".into()));
        assert_eq!(p("G2_1", "Arredores de Vastiri"), Aprendido(2, "Vastiri Outskirts".into()));
        assert_eq!(p("G3_9", "Nome Que Não Existe"), Desconhecido);
        assert_eq!(p("MapBluff", "Penhasco"), Ignorado);
        let c = codigos::confirmacoes(&b, &a);
        let est = |cod: &str| c.as_array().unwrap().iter().find(|x| x["codigo"] == cod).map(|x| x["estado"].as_str().unwrap().to_string());
        assert_eq!(est("G1_15").as_deref(), Some("ok"));
        for pref in ["G1_", "G2_", "G4_", "G5_", "G6_"] {
            assert_eq!(est(pref).as_deref(), Some("ok"), "{}", pref);
        }
        assert_eq!(est("G3_").as_deref(), Some("pendente"));
        // só G1_15 é suposição: os outros códigos do Ato 1 não aparecem na lista
        assert_eq!(c.as_array().unwrap().iter().filter(|x| x["tipo"] == "codigo").count(), 1);
    }

    #[test]
    fn opacidade_antiga_vira_fundo_do_overlay() {
        let mut c = config_padrao();
        c["opacidade"] = json!(0.4);
        migrar_config(&mut c);
        assert_eq!(c["ov_fundo"], json!(40));
        assert!(c.get("opacidade").is_none());
        let mut n = config_padrao();
        migrar_config(&mut n);
        assert_eq!((n["ov_fundo"].clone(), n["ov_texto"].clone(), n["ov_fundo_mouse"].clone()), (json!(88), json!(100), json!(true)));
    }

    #[test]
    fn flags_do_webview_pelo_fundo_transparente() {
        let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let base = conf["app"]["windows"][0]["additionalBrowserArgs"].as_str().unwrap();
        let com = args_navegador(base, true);
        let sem = args_navegador(base, false);
        assert!(com.contains("--in-process-gpu --disable-gpu-rasterization") && !com.contains("--disable-gpu-compositing"));
        assert!(sem.contains("--disable-gpu --disable-gpu-compositing") && !sem.contains("--in-process-gpu"));
        for a in [&com, &sem] {
            assert!(a.contains("--renderer-process-limit=1") && a.contains("--js-flags=--lite-mode"));
        }
        assert_eq!(args_navegador(&sem, true), com); // trocar de um para o outro não acumula flags
        assert_eq!(conf["app"]["windows"][0]["create"], json!(false));
    }

    #[test]
    fn atalho_global_repetido_ou_invalido_e_recusado() {
        let c = config_padrao();
        // todos os padrões são válidos e diferentes entre si
        for (k, _) in ATALHOS_GLOBAIS {
            assert_eq!(conferir_atalho(&c, k, c[k].as_str().unwrap()), Ok(()), "{k}");
        }
        assert_eq!(conferir_atalho(&c, "atalho_modo", "ctrl+shift+b"), Err("repetido:atalho_mostrar".into()));
        assert_eq!(conferir_atalho(&c, "atalho_modo", "Ctrl+Shift+NãoExiste"), Err("invalido".into()));
        assert_eq!(conferir_atalho(&c, "atalho_modo", "Ctrl+Alt+F9"), Ok(()));
        // o próprio atalho não conta como repetição
        assert_eq!(conferir_atalho(&c, "atalho_mostrar", "Ctrl+Shift+B"), Ok(()));
    }

    #[cfg(windows)]
    #[test]
    fn seta_so_o_fundo_fica_transparente() {
        // pixel de fundo (COLORREF 0x0E1014 = R 14, G 10, B 0E; no DIB vem B G R A) e pixel de texto
        let mut px = vec![0x0E, 0x10, 0x14, 0, 0xE6, 0xC7, 0x7A, 0];
        crate::clip::alfa_pixels(&mut px, 0, 100);
        assert_eq!(&px[..4], &[0, 0, 0, 0]); // fundo 0%: some
        assert_eq!(&px[4..], &[0xE6, 0xC7, 0x7A, 255]); // texto 100%: intacto
        let mut px = vec![0x0E, 0x10, 0x14, 0, 0xE6, 0xC7, 0x7A, 0];
        crate::clip::alfa_pixels(&mut px, 40, 60);
        assert_eq!(px[3], 102); // 40% de 255
        assert_eq!(px[7], 153); // texto nunca abaixo de 60%
        assert_eq!(px[4], (0xE6u32 * 153 / 255) as u8); // pré-multiplicado
    }
}
