//! Etapas do guia (Atos 1-2, 2-3…) e leitor dos arquivos .build exportados da Mobalytics.
//! Código puro (sem Windows), coberto por testes no fim do arquivo.
//!
//! Formato de uma etapa (igual para o JSON da build e para o que vem de um .build):
//! `{id, nome{pt,en}, atos?[a,b], niveis?[a,b], atributos_suporte?, gemas[{nome, set, suportes[], nivel?,
//!   suportes_nivel?{}}], equipamento{espaco: {nome, base, unico, mods[], notas?[], nivel?} | {set1, set2}},
//!   prioridade_equipamento[], notaveis_arvore_em_ordem[], ascendencia_em_ordem[], passivas_ids_jogo[], arquivo_build?}`

use crate::itens;
use serde_json::{json, Map, Value};

// ------------------------------------------------------------------ etapa atual

fn faixa(v: &Value) -> Option<(u32, u32)> {
    let a = v.as_array()?;
    let i = a.first()?.as_u64()? as u32;
    Some((i, a.get(1).and_then(Value::as_u64).map(|x| x as u32).unwrap_or(i)))
}

/// Etapa atual: pelo nível quando todas as etapas têm faixa de nível (.build com "(1-15)");
/// senão pelo ato do Client.txt: a última etapa cujo primeiro ato já chegou (Ato 4 → "Atos 4-5+").
pub fn indice(b: &Value, ato: u32, nivel: u32) -> Option<usize> {
    let et = b["etapas"].as_array().filter(|e| !e.is_empty())?;
    let por_nivel = et.iter().all(|e| faixa(&e["niveis"]).is_some());
    let mut atual = 0;
    for (i, e) in et.iter().enumerate() {
        let ini = if por_nivel { faixa(&e["niveis"]).map(|f| (f.0, nivel)) } else { faixa(&e["atos"]).map(|f| (f.0, ato)) };
        if let Some((ini, agora)) = ini {
            if agora > 0 && ini <= agora {
                atual = i;
            }
        }
    }
    Some(atual)
}

// ------------------------------------------------------------------ equipamento

/// (chave do espaço, set de armas, item) de cada espaço da etapa; armas com set1/set2.
pub fn itens_da_etapa(e: &Value) -> Vec<(String, Option<u8>, &Value)> {
    let mut v = Vec::new();
    if let Some(o) = e["equipamento"].as_object() {
        for (k, it) in o {
            if it.get("set1").is_some() || it.get("set2").is_some() {
                for (s, n) in [("set1", 1u8), ("set2", 2)] {
                    if it[s].is_object() {
                        v.push((k.clone(), Some(n), &it[s]));
                    }
                }
            } else {
                v.push((k.clone(), None, it));
            }
        }
    }
    v
}

/// Espaço da seta de itens (itens.rs) para um espaço da etapa. Frascos e talismãs ficam de fora.
pub fn espaco_item(chave: &str, item: &Value) -> Option<&'static str> {
    Some(match chave {
        "amulet" => "amuleto",
        "belt" => "cinto",
        "body" => "corpo",
        "boots" => "botas",
        "gloves" => "luvas",
        "helmet" => "elmo",
        "leftRing" | "rightRing" => "anel",
        "mainHand" => "arma",
        "offHand" => {
            let b = item["base"].as_str().unwrap_or("").to_lowercase();
            let n = item["nome"].as_str().unwrap_or("").to_lowercase();
            let mao2 = ["shield", "focus", "quiver", "buckler"];
            if mao2.iter().any(|x| b.contains(x) || n.contains(x)) { "mao2" } else { "arma" }
        }
        _ => return None,
    })
}

/// Texto em inglês de um afixo (string simples ou {pt, en}).
pub fn mod_en(m: &Value) -> Option<&str> {
    m.as_str().or_else(|| m["en"].as_str())
}

fn unidade_padrao(k: &str) -> f64 {
    match k {
        "nivel_melee" | "nivel_proj" | "nivel_magia" | "roubo_vida" => 1.0,
        "vel_ataque" | "vel_conj" | "fis_plano" | "frio_plano" | "raio_plano" => 5.0,
        "vida" | "mana" | "es" | "dano_magia" | "dano_frio" | "dano_raio" | "fis_pct" => 20.0,
        "armadura" | "evasao" => 100.0,
        _ => 10.0,
    }
}

/// Pesos da seta para a etapa: o que o guia pede em cada espaço passa a contar nele
/// (ex.: Espírito e +nível de projétil no amuleto). Stats novos entram com peso "alto";
/// resistências com teto de 75%. Marca o que veio da etapa para não salvar como peso do usuário.
pub fn pesos(base: &Value, e: &Value) -> Value {
    let mut p = if base.is_object() { base.clone() } else { json!({}) };
    if !p["stats"].is_object() {
        p["stats"] = json!({});
    }
    for (chave, _, it) in itens_da_etapa(e) {
        let Some(esp) = espaco_item(&chave, it) else { continue };
        for m in it["mods"].as_array().into_iter().flatten() {
            let Some((af, _)) = mod_en(m).and_then(itens::afixo_da_linha) else { continue };
            for k in af.chaves {
                // na arma, dano físico e velocidade de ataque já estão no DPS físico
                let k = if esp == "arma" && matches!(*k, "fis_plano" | "fis_pct" | "vel_ataque") { "dps_fisico" } else { k };
                let st = &mut p["stats"][k];
                if st.is_object() {
                    if let Some(a) = st["espacos"].as_array_mut() {
                        if !a.iter().any(|x| x == esp) {
                            a.push(json!(esp));
                            let ex = st["espacos_etapa"].as_array().cloned().unwrap_or_default();
                            st["espacos_etapa"] = json!(ex.into_iter().chain([json!(esp)]).collect::<Vec<_>>());
                        }
                    }
                } else {
                    let mut n = json!({"rotulo": k, "peso": "alto", "unidade": unidade_padrao(k), "espacos": [esp], "da_etapa": true});
                    if k.starts_with("res_") {
                        n["teto"] = json!(75);
                    }
                    *st = n;
                }
            }
        }
    }
    p["etapa"] = e["id"].clone();
    p
}

/// Tira dos pesos o que foi posto pela etapa (antes de salvar os pesos editados pelo usuário).
pub fn limpar_etapa(p: &mut Value) {
    if let Some(o) = p["stats"].as_object_mut() {
        o.retain(|_, s| s["da_etapa"] != json!(true));
        for s in o.values_mut() {
            if let Some(ex) = s["espacos_etapa"].as_array().cloned() {
                if let Some(a) = s["espacos"].as_array_mut() {
                    a.retain(|x| !ex.contains(x));
                }
                s.as_object_mut().map(|m| m.remove("espacos_etapa"));
            }
        }
    }
    p.as_object_mut().map(|m| m.remove("etapa"));
}

/// Ao carregar a build: afixos viram {pt, en} (português do poe2db quando conferido) e os que
/// ficam só em inglês entram em "faltando".
pub fn enriquecer(b: &mut Value) {
    let mut sem: Vec<String> = Vec::new();
    for e in b["etapas"].as_array_mut().into_iter().flatten() {
        // a tela só mostra quantas são: a lista de ids fica no arquivo (usada ao juntar um .build)
        if let Some(n) = e["passivas_ids_jogo"].as_array().map(Vec::len) {
            e["passivas_n"] = json!(n);
            e.as_object_mut().map(|o| o.remove("passivas_ids_jogo"));
        }
        let Some(eq) = e["equipamento"].as_object_mut() else { continue };
        for it in eq.values_mut() {
            let alvos: Vec<&mut Value> = if it.get("set1").is_some() || it.get("set2").is_some() {
                it.as_object_mut().unwrap().values_mut().collect()
            } else {
                vec![it]
            };
            for it in alvos {
                for m in it["mods"].as_array_mut().into_iter().flatten() {
                    if let Some(s) = m.as_str().map(String::from) {
                        let pt = itens::afixo_pt(&s);
                        if pt.is_none() && !sem.contains(&s) {
                            sem.push(s.clone());
                        }
                        *m = json!({"pt": pt.unwrap_or_else(|| s.clone()), "en": s});
                    }
                }
            }
        }
    }
    if !sem.is_empty() {
        let l = sem.join(" · ");
        if let Some(f) = b["faltando"].as_array_mut() {
            f.push(json!({
                "pt": format!("Afixos sem tradução conferida no poe2db (aparecem em inglês): {l}."),
                "en": format!("Affixes without a checked Portuguese translation on poe2db (shown in English): {l}."),
            }));
        }
    }
}

// ------------------------------------------------------------------ leitor de .build

/// Tabela offline id do jogo -> nome (assets/ids-poe2db.json, montada por scripts/tabela-ids-poe2db.py).
pub fn tabela() -> Value {
    serde_json::from_str(include_str!("../../assets/ids-poe2db.json")).unwrap_or(Value::Null)
}

/// Ascendências conferidas (id do .build -> nome em inglês). O resto aparece como o id.
const ASCENDENCIAS: [(&str, &str); 1] = [("Shadow2", "Infiltrator")];

/// Tira a marcação da Mobalytics: `<b>{texto}`, `<rgb(…)>{texto}`.
fn sem_marcacao(s: &str) -> String {
    let (mut out, mut dentro) = (String::new(), false);
    for c in s.chars() {
        match c {
            '<' => dentro = true,
            '>' => dentro = false,
            '{' | '}' => {}
            c if !dentro => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "additional_text": nome do item na 1ª linha, afixos numerados ("1. …") e o resto como notas.
pub fn ler_texto_item(t: &str) -> (Option<String>, Vec<String>, Vec<String>) {
    let mut linhas = t.lines();
    let primeira = linhas.next().unwrap_or("");
    let nota_na_1a = primeira.contains('<') || primeira.contains('{') || primeira.trim_end().ends_with(':') || primeira.contains("Priority");
    let nome = (!nota_na_1a).then(|| sem_marcacao(primeira)).filter(|s| !s.is_empty());
    let (mut mods, mut notas) = (Vec::new(), Vec::new());
    let resto = if nota_na_1a { std::iter::once(primeira).chain(linhas).collect::<Vec<_>>() } else { linhas.collect() };
    for l in resto {
        let l = sem_marcacao(l);
        if l.is_empty() {
            continue;
        }
        let num = l.split_once(". ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        match num {
            Some((_, m)) => mods.push(m.trim().to_string()),
            None => notas.push(l),
        }
    }
    (nome, mods, notas)
}

fn ultimo_seg(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

/// Nome em inglês pelo id (gema: último trecho do Metadata; passiva: id puro). None = sem nome.
fn nome_id<'a>(tab: &'a Value, grupo: &str, id: &str) -> Option<&'a str> {
    tab[grupo][id]["en"].as_str()
}

fn guardar_nome(nomes: &mut Map<String, Value>, tab: &Value, grupo: &str, id: &str) {
    if let Some(en) = nome_id(tab, grupo, id) {
        let pt = tab[grupo][id]["pt"].as_str().unwrap_or(en);
        nomes.entry(en.to_string()).or_insert_with(|| json!({"pt": pt, "en": en}));
    }
}

/// "Acts 1-2", "Act 3-4", "Act 1" -> atos; "(1-15)" -> níveis.
fn atos_e_niveis(nome: &str) -> (Option<[u32; 2]>, Option<[u32; 2]>) {
    let nums = |s: &str| -> Vec<u32> { s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect() };
    let niveis = nome.find('(').and_then(|i| nome[i..].find(')').map(|j| &nome[i + 1..i + j])).map(nums).filter(|n| n.len() == 2).map(|n| [n[0], n[1]]);
    let low = nome.to_lowercase();
    let atos = low.find("act").map(|i| {
        let resto = &low[i..];
        let fim = resto.find(['(', '-'].as_ref()).map(|j| {
            // inclui "1-2" depois de "acts "
            let r = &resto[j..];
            if r.starts_with('-') { j + 1 + r[1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len() - 1) } else { j }
        }).unwrap_or(resto.len());
        nums(&resto[..fim])
    }).filter(|n| !n.is_empty() && n.len() <= 2).map(|n| [n[0], *n.last().unwrap()]);
    (atos, niveis)
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in itens::sem_acento(&s.to_lowercase()).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Lê um .build e devolve a etapa, os nomes usados ({EN: {pt, en}}) e os ids sem nome.
pub fn ler_build(txt: &str, tab: &Value) -> Result<(Value, Map<String, Value>, Vec<String>), String> {
    let b: Value = serde_json::from_str(txt.trim_start_matches('\u{feff}')).map_err(|e| format!(".build: {e}"))?;
    if !b["skills"].is_array() && !b["passives"].is_array() {
        return Err(".build: sem skills/passives".into());
    }
    let mut nomes = Map::new();
    let mut sem_nome: Vec<String> = Vec::new();
    let nome_gema = |id: &str, nomes: &mut Map<String, Value>, sem: &mut Vec<String>| -> String {
        let s = ultimo_seg(id);
        guardar_nome(nomes, tab, "gemas", s);
        match nome_id(tab, "gemas", s) {
            Some(n) => n.to_string(),
            None => {
                if !sem.contains(&s.to_string()) {
                    sem.push(s.to_string());
                }
                s.to_string()
            }
        }
    };
    let ini = |v: &Value| v["level_interval"][0].as_u64();
    let mut gemas = Vec::new();
    for sk in b["skills"].as_array().into_iter().flatten() {
        let nome = nome_gema(sk["id"].as_str().unwrap_or(""), &mut nomes, &mut sem_nome);
        let mut sups = Vec::new();
        let mut sup_nivel = Map::new();
        for s in sk["support_skills"].as_array().into_iter().flatten() {
            let n = nome_gema(s["id"].as_str().unwrap_or(""), &mut nomes, &mut sem_nome);
            if let Some(l) = ini(s).filter(|l| *l > 1) {
                sup_nivel.insert(n.clone(), json!(l));
            }
            sups.push(json!(n));
        }
        // sem "set": o .build não diz em que set de armas a gema fica
        let mut g = json!({"nome": nome, "suportes": sups});
        if let Some(l) = ini(sk) {
            g["nivel"] = json!(l);
        }
        if !sup_nivel.is_empty() {
            g["suportes_nivel"] = Value::Object(sup_nivel);
        }
        gemas.push(g);
    }
    // passivas: notáveis/keystones pelo nome; ascendência à parte; pequenas sem nome
    let (mut notaveis, mut asc, mut ids, mut sem_passiva) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for p in b["passives"].as_array().into_iter().flatten() {
        let Some(id) = p["id"].as_str() else { continue };
        ids.push(json!(id));
        match nome_id(tab, "passivas", id) {
            Some(n) => {
                guardar_nome(&mut nomes, tab, "passivas", id);
                let alvo = if id.starts_with("Ascendancy") { &mut asc } else { &mut notaveis };
                if !alvo.contains(&json!(n)) {
                    alvo.push(json!(n));
                }
            }
            None => sem_passiva.push(id.to_string()),
        }
    }
    // equipamento
    let mut eq = Map::new();
    let (mut frascos, mut charms) = (0, 0);
    for s in b["inventory_slots"].as_array().into_iter().flatten() {
        let inv = s["inventory_id"].as_str().unwrap_or("");
        let (nome, mods, notas) = ler_texto_item(s["additional_text"].as_str().unwrap_or(""));
        let mut it = json!({"nome": nome, "base": null, "unico": false, "mods": mods});
        if !notas.is_empty() {
            it["notas"] = json!(notas);
        }
        if let Some(l) = ini(s) {
            it["nivel"] = json!(l);
        }
        let (chave, set) = match inv {
            "Weapon1" => ("mainHand", Some("set1")),
            "Weapon2" => ("mainHand", Some("set2")),
            "Offhand1" => ("offHand", Some("set1")),
            "Offhand2" => ("offHand", Some("set2")),
            "Helm1" => ("helmet", None),
            "BodyArmour1" => ("body", None),
            "Gloves1" => ("gloves", None),
            "Boots1" => ("boots", None),
            "Amulet1" => ("amulet", None),
            "Belt1" => ("belt", None),
            "Ring1" => ("leftRing", None),
            "Ring2" => ("rightRing", None),
            x if x.starts_with("Flask") => {
                frascos += 1;
                (if frascos == 1 { "flask1" } else { "flask2" }, None)
            }
            x if x.starts_with("Charm") => {
                charms += 1;
                (["charm1", "charm2", "charm3"][(charms - 1).min(2)], None)
            }
            _ => continue,
        };
        match set {
            Some(st) => {
                if !eq.get(chave).is_some_and(Value::is_object) {
                    eq.insert(chave.into(), json!({}));
                }
                eq[chave][st] = it;
            }
            None => {
                eq.insert(chave.into(), it);
            }
        }
    }
    let nome = b["name"].as_str().unwrap_or("").trim().to_string();
    let (atos, niveis) = atos_e_niveis(&nome);
    let mut e = json!({
        "id": slug(&nome),
        "nome": {"pt": nome, "en": nome},
        "gemas": gemas,
        "equipamento": eq,
        "notaveis_arvore_em_ordem": notaveis,
        "ascendencia_em_ordem": asc,
        "passivas_ids_jogo": ids,
        "passivas_sem_nome": sem_passiva,
        "arquivo_build": nome,
        "autor": b["author"],
        "link": b["link"],
        "ascendancy": b["ascendancy"],
    });
    if let Some(a) = atos {
        e["atos"] = json!(a);
    }
    if let Some(n) = niveis {
        e["niveis"] = json!(n);
    }
    Ok((e, nomes, sem_nome))
}

/// Nome da build a partir dos nomes das etapas ("Act 1 (1-15) - Cold Spark Sorceress Leag"): a parte
/// depois de " - " que todos têm em comum, em palavras inteiras (a Mobalytics corta o nome). Quando
/// essa parte é só o autor ("… - Screamheart's"), usa o nome do arquivo.
fn nome_da_build(etapas: &[&str], autor: &str, arquivo: &str) -> String {
    let sufixos: Vec<&str> = etapas.iter().map(|n| n.split_once(" - ").map(|x| x.1.trim()).unwrap_or(n.trim())).collect();
    let mut comum: Vec<&str> = sufixos.first().map(|s| s.split_whitespace().collect()).unwrap_or_default();
    for s in &sufixos[1..] {
        let p: Vec<&str> = s.split_whitespace().collect();
        let n = comum.iter().zip(&p).take_while(|(a, b)| a == b).count();
        comum.truncate(n); // a última palavra pode estar cortada em um dos nomes ("Leag" / "Lea")
    }
    let nome = comum.join(" ");
    let a = autor.trim().to_lowercase();
    if nome.is_empty() || (!a.is_empty() && nome.to_lowercase().starts_with(&a)) {
        let f = arquivo.trim_end_matches(".build").trim();
        return if f.is_empty() { etapas.first().copied().unwrap_or("").to_string() } else { f.to_string() };
    }
    nome
}

/// Junta o que o .build tem numa etapa do JSON da build (mesmo "arquivo_build"):
/// nível de entrada de gemas, suportes e itens, ids de passivas e notas do item. O resto fica do JSON.
pub fn mesclar_etapa(alvo: &mut Value, lida: &Value) {
    for g in alvo["gemas"].as_array_mut().into_iter().flatten() {
        if let Some(l) = lida["gemas"].as_array().and_then(|a| a.iter().find(|x| x["nome"] == g["gema"] || x["nome"] == g["nome"])) {
            for k in ["nivel", "suportes_nivel"] {
                if !l[k].is_null() {
                    g[k] = l[k].clone();
                }
            }
        }
    }
    let lidos = itens_da_etapa(lida).into_iter().map(|(k, s, it)| (k, s, it.clone())).collect::<Vec<_>>();
    if let Some(eq) = alvo["equipamento"].as_object_mut() {
        for (k, s, it) in lidos {
            let dest = match s {
                Some(n) => eq.get_mut(&k).map(|v| &mut v[if n == 1 { "set1" } else { "set2" }]),
                None => eq.get_mut(&k),
            };
            let Some(d) = dest.filter(|d| d.is_object()) else { continue };
            for c in ["nivel", "notas"] {
                if !it[c].is_null() && d[c].is_null() {
                    d[c] = it[c].clone();
                }
            }
        }
    }
    if alvo["passivas_ids_jogo"].as_array().map_or(true, |a| a.is_empty()) {
        alvo["passivas_ids_jogo"] = lida["passivas_ids_jogo"].clone();
    }
    alvo["arquivo_build_lido"] = json!(true);
}

/// Importa um ou mais .build (nome do arquivo, texto). Arquivos cuja etapa existe numa build
/// conhecida (mesmo "arquivo_build") são juntados a ela; os demais viram uma build nova.
/// Devolve as builds a salvar na pasta do usuário e um resumo.
pub fn importar(arquivos: &[(String, String)], existentes: &[Value], tab: &Value) -> Result<(Vec<Value>, Value), String> {
    let mut mescladas: Vec<Value> = Vec::new();
    let mut novas: Vec<(Value, Map<String, Value>, Vec<String>)> = Vec::new();
    let mut erros = Vec::new();
    for (arq, txt) in arquivos {
        match ler_build(txt, tab) {
            Ok((mut e, nomes, sem)) => {
                e["arquivo"] = json!(arq);
                let nome = e["arquivo_build"].clone();
                // procura nas builds já juntadas nesta importação e depois nas existentes
                let achou = mescladas.iter().chain(existentes.iter()).find(|b| b["etapas"].as_array().is_some_and(|a| a.iter().any(|x| x["arquivo_build"] == nome))).cloned();
                match achou {
                    Some(mut b) => {
                        if let Some(x) = b["etapas"].as_array_mut().and_then(|a| a.iter_mut().find(|x| x["arquivo_build"] == nome)) {
                            mesclar_etapa(x, &e);
                        }
                        mescladas.retain(|m| m["id"] != b["id"]);
                        mescladas.push(b);
                    }
                    None => novas.push((e, nomes, sem)),
                }
            }
            Err(er) => erros.push(format!("{arq}: {er}")),
        }
    }
    let mut saida = mescladas.clone();
    if !novas.is_empty() {
        // etapas em ordem de nível (ou de ato)
        novas.sort_by_key(|(e, _, _)| (faixa(&e["niveis"]).map(|f| f.0).unwrap_or(999), faixa(&e["atos"]).map(|f| f.0).unwrap_or(999)));
        let p = novas[0].0.clone();
        let autor = p["autor"].as_str().unwrap_or("").trim().to_string();
        let nomes_et: Vec<&str> = novas.iter().filter_map(|(e, _, _)| e["arquivo_build"].as_str()).collect();
        let nome_b = nome_da_build(&nomes_et, &autor, p["arquivo"].as_str().unwrap_or(""));
        let asc_id = p["ascendancy"].as_str().unwrap_or("").to_string();
        let asc = ASCENDENCIAS.iter().find(|a| a.0 == asc_id).map(|a| a.1.to_string());
        let mut nomes = Map::new();
        let mut sem_gema: Vec<String> = Vec::new();
        let mut sem_passiva: Vec<String> = Vec::new();
        let mut etapas = Vec::new();
        for (mut e, n, s) in novas {
            nomes.extend(n);
            for x in s {
                if !sem_gema.contains(&x) {
                    sem_gema.push(x);
                }
            }
            for x in e["passivas_sem_nome"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !sem_passiva.iter().any(|y| y == x) {
                    sem_passiva.push(x.to_string());
                }
            }
            if let Some(o) = e.as_object_mut() {
                for k in ["autor", "link", "ascendancy", "passivas_sem_nome", "arquivo"] {
                    o.remove(k);
                }
            }
            etapas.push(e);
        }
        let mut faltando = vec![json!({
            "pt": "O arquivo .build não traz o set de armas de cada gema, a prioridade de equipamento nem a ordem dos notáveis.",
            "en": "The .build file doesn't have each gem's weapon set, the gear priority or the notable order."
        })];
        if !sem_gema.is_empty() {
            let l = sem_gema.join(", ");
            faltando.push(json!({"pt": format!("Gemas sem nome na tabela do poe2db (aparece o id): {l}."), "en": format!("Gems without a name in the poe2db table (the id is shown): {l}.")}));
        }
        if !sem_passiva.is_empty() {
            let l = sem_passiva.join(", ");
            faltando.push(json!({
                "pt": format!("Passivas sem nome no poe2db ({} — passivas pequenas não têm nome próprio): {l}.", sem_passiva.len()),
                "en": format!("Passives without a name on poe2db ({} — small passives have no name of their own): {l}.", sem_passiva.len()),
            }));
        }
        if asc.is_none() && !asc_id.is_empty() {
            faltando.push(json!({"pt": format!("Ascendência sem nome conferido: {asc_id}."), "en": format!("Ascendancy without a checked name: {asc_id}.")}));
        }
        let id = format!("importada-{}", slug(&format!("{autor} {nome_b}")));
        let titulo = if autor.is_empty() { nome_b.clone() } else { format!("{nome_b} — {autor}") };
        let b = json!({
            "esquema": 1,
            "id": id,
            "nome": titulo,
            "autor": autor,
            "url": p["link"],
            "classe_ascendencia": asc.clone().unwrap_or(asc_id),
            "importada": true,
            "fonte": {"pt": "Importada de arquivos .build da Mobalytics.", "en": "Imported from Mobalytics .build files."},
            "etapas": etapas,
            "nomes": nomes,
            "faltando": faltando,
            "pesosItens": {"stats": {}, "nota": {"pt": "Pesos montados pelos afixos de cada etapa do .build.", "en": "Weights built from each .build stage's affixes."}},
        });
        saida.push(b);
    }
    if saida.is_empty() {
        return Err(erros.join("\n"));
    }
    let resumo = json!({
        "builds": saida.iter().map(|b| json!({"id": b["id"], "nome": b["nome"], "etapas": b["etapas"].as_array().map_or(0, Vec::len)})).collect::<Vec<_>>(),
        "mescladas": mescladas.iter().map(|b| b["id"].clone()).collect::<Vec<_>>(),
        "erros": erros,
    });
    Ok((saida, resumo))
}

// ------------------------------------------------------------------ testes

#[cfg(test)]
mod testes {
    use super::*;

    fn build_shadow() -> Value {
        serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap()
    }

    #[test]
    fn etapa_pelo_ato() {
        let b = json!({"etapas": [{"id": "a", "atos": [1, 2]}, {"id": "b", "atos": [2, 3]}, {"id": "c", "atos": [3, 4]}, {"id": "d", "atos": [4, 5]}]});
        assert_eq!(indice(&b, 0, 0), Some(0));
        assert_eq!(indice(&b, 1, 5), Some(0));
        assert_eq!(indice(&b, 2, 5), Some(1));
        assert_eq!(indice(&b, 3, 5), Some(2));
        assert_eq!(indice(&b, 4, 5), Some(3));
        assert_eq!(indice(&b, 6, 5), Some(3));
    }

    #[test]
    fn etapa_pelo_nivel() {
        let b = json!({"etapas": [{"id": "a", "atos": [1, 1], "niveis": [1, 15]}, {"id": "b", "niveis": [16, 30]}, {"id": "c", "niveis": [56, 95]}]});
        assert_eq!(indice(&b, 3, 10), Some(0));
        assert_eq!(indice(&b, 1, 20), Some(1));
        assert_eq!(indice(&b, 1, 60), Some(2));
    }

    #[test]
    fn atos_e_niveis_do_nome() {
        assert_eq!(atos_e_niveis("🔰 Leveling: Acts 1-2 - Screamheart's"), (Some([1, 2]), None));
        assert_eq!(atos_e_niveis("🔰 Leveling: Acts 4-5+ - Screamheart's"), (Some([4, 5]), None));
        assert_eq!(atos_e_niveis("Act 3-4 (31-55) - Cold Spark"), (Some([3, 4]), Some([31, 55])));
        assert_eq!(atos_e_niveis("Act 1 (1-15) - Cold Spark"), (Some([1, 1]), Some([1, 15])));
        assert_eq!(atos_e_niveis("End game (56-95) - Cold Spark"), (None, Some([56, 95])));
    }

    #[test]
    fn texto_do_item_com_marcacao() {
        let (n, m, notas) = ler_texto_item("Glass Shank\n1. 40% increased Physical Damage\n2. Adds 1 to 4 Physical Damage");
        assert_eq!(n.as_deref(), Some("Glass Shank"));
        assert_eq!(m, vec!["40% increased Physical Damage", "Adds 1 to 4 Physical Damage"]);
        assert!(notas.is_empty());
        let (n, m, notas) = ler_texto_item("<b>{Gloves Modifiers Priority:}\n\n◆ Energy Shield\n✶ Use <rgb(242, 191, 67)>{Maligaro's Virtuosity} if you can");
        assert_eq!(n, None);
        assert!(m.is_empty());
        assert_eq!(notas, vec!["Gloves Modifiers Priority:", "◆ Energy Shield", "✶ Use Maligaro's Virtuosity if you can"]);
    }

    #[test]
    fn pesos_da_etapa_4_5_contam_espirito_e_projetil_no_amuleto() {
        let b = build_shadow();
        let et = b["etapas"].as_array().unwrap();
        let base = &b["pesosItens"];
        let p1 = pesos(base, &et[0]);
        let p4 = pesos(base, &et[3]);
        assert!(p1["stats"]["espirito"].is_null() && p1["stats"]["nivel_proj"].is_null());
        assert_eq!(p4["stats"]["espirito"]["espacos"], json!(["amuleto"]));
        assert_eq!(p4["stats"]["nivel_proj"]["espacos"], json!(["amuleto"]));
        assert_eq!(p4["stats"]["vel_ataque"]["espacos"], json!(["luvas"]));
        // o que veio da etapa sai antes de salvar os pesos do usuário
        let mut l = p4.clone();
        limpar_etapa(&mut l);
        assert!(l["stats"]["espirito"].is_null());
        assert_eq!(l["stats"]["fis_plano"]["espacos"], base["stats"]["fis_plano"]["espacos"]);
    }

    #[test]
    fn afixos_ganham_portugues() {
        let mut b = build_shadow();
        enriquecer(&mut b);
        let am = &b["etapas"][3]["equipamento"]["amulet"]["mods"];
        assert_eq!(am[2], json!({"pt": "+30 de espírito", "en": "+30 to Spirit"}));
        assert_eq!(am[3]["pt"], "+2 ao nível de todas as habilidades de projétil");
        let anel = &b["etapas"][0]["equipamento"]["leftRing"]["mods"];
        assert_eq!(anel[0]["pt"], "Leeches 0.5% of Physical Damage as Life");
        assert!(b["faltando"].as_array().unwrap().iter().any(|f| f["pt"].as_str().unwrap().contains("Leeches 0.5%")));
    }

    const BUILD: &str = r#"{"author":"Fulano","link":"https://x/y","ascendancy":"Shadow2","name":"🔰 Leveling: Acts 1-2 - Fulano",
      "skills":[{"id":"Metadata/Items/Gems/SkillGemWhirlingBlades","level_interval":[22,100],
        "support_skills":[{"id":"Metadata/Items/Gem/SupportGemMartialTempoTwo"},{"id":"Metadata/Items/Gem/SupportGemXyzNaoExiste"}]}],
      "passives":[{"id":"shadow_class_start7"},{"id":"attack_speed25"},{"id":"AscendancyShadow2Notable4"}],
      "inventory_slots":[{"inventory_id":"Amulet1","level_interval":[35,100],"additional_text":"Gold Amulet\n1. +30 to Spirit\n2. +2 to Level of all Projectile Skills"},
        {"inventory_id":"Weapon1","additional_text":"Glass Shank"},{"inventory_id":"Flask1","additional_text":"Lesser Life Flask"},
        {"inventory_id":"Flask1","additional_text":"Lesser Mana Flask"}]}"#;

    #[test]
    fn le_build_com_tabela_offline() {
        let tab = tabela();
        let (e, nomes, sem) = ler_build(BUILD, &tab).unwrap();
        assert_eq!(e["gemas"][0]["nome"], "Whirling Blades");
        assert_eq!(e["gemas"][0]["nivel"], 22);
        assert_eq!(e["gemas"][0]["suportes"][0], "Rapid Attacks II");
        assert_eq!(e["gemas"][0]["suportes"][1], "SupportGemXyzNaoExiste"); // sem nome: aparece o id
        assert_eq!(sem, vec!["SupportGemXyzNaoExiste"]);
        assert_eq!(e["notaveis_arvore_em_ordem"], json!(["Nimble Hands"]));
        assert_eq!(e["ascendencia_em_ordem"], json!(["The Grand Heist"]));
        assert_eq!(e["passivas_sem_nome"], json!(["attack_speed25"]));
        assert_eq!(e["atos"], json!([1, 2]));
        let am = &e["equipamento"]["amulet"];
        assert_eq!(am["nome"], "Gold Amulet");
        assert_eq!(am["nivel"], 35);
        assert_eq!(am["mods"][0], "+30 to Spirit");
        assert_eq!(e["equipamento"]["mainHand"]["set1"]["nome"], "Glass Shank");
        assert_eq!(e["equipamento"]["flask2"]["nome"], "Lesser Mana Flask");
        assert_eq!(nomes["Rapid Attacks II"]["pt"], "Ataques Rápidos II");
        assert_eq!(nomes["Nimble Hands"]["pt"], "Mãos Ágeis");
    }

    #[test]
    fn importa_nova_ou_junta_com_o_guia() {
        let tab = tabela();
        // sem build parecida: vira build nova, com o que falta listado
        let (bs, r) = importar(&[("a.build".into(), BUILD.into())], &[], &tab).unwrap();
        assert_eq!(bs.len(), 1);
        let b = &bs[0];
        assert_eq!(b["classe_ascendencia"], "Infiltrator");
        assert!(b["id"].as_str().unwrap().starts_with("importada-"));
        let f = b["faltando"].to_string();
        assert!(f.contains("SupportGemXyzNaoExiste") && f.contains("attack_speed25"));
        assert_eq!(r["mescladas"], json!([]));
        // a etapa existe no guia (mesmo "arquivo_build"): junta os níveis do .build e mantém o resto
        let mut guia = build_shadow();
        guia["etapas"][0]["arquivo_build"] = json!("🔰 Leveling: Acts 1-2 - Fulano");
        guia["etapas"][0]["gemas"].as_array_mut().unwrap().push(json!({"nome": "Whirling Blades", "set": 1, "suportes": []}));
        let (bs, r) = importar(&[("a.build".into(), BUILD.into())], &[guia], &tab).unwrap();
        assert_eq!(r["mescladas"], json!(["shadow-adagas"]));
        let e = &bs[0]["etapas"][0];
        assert_eq!(e["gemas"].as_array().unwrap().last().unwrap()["nivel"], 22);
        assert_eq!(e["gemas"].as_array().unwrap().last().unwrap()["set"], 1); // o set fica do JSON
        assert_eq!(e["equipamento"]["amulet"]["nivel"], 35);
        assert_eq!(e["equipamento"]["amulet"]["nome"], "Amber Amulet"); // item do guia não é trocado
        assert_eq!(e["arquivo_build_lido"], true);
    }

    #[test]
    fn nome_da_build_importada() {
        let cold = ["Act 1 (1-15) - Cold Spark Sorceress Leag", "Act 2 (16-30) - Cold Spark Sorceress Lea", "End game (56-95) - Cold Spark Sorceress"];
        assert_eq!(nome_da_build(&cold, "Asmodeus", "x.build"), "Cold Spark Sorceress");
        assert_eq!(nome_da_build(&["🔰 Leveling: Acts 1-4 - Screamheart's"], "Screamheart", "Screamheart's ShadowDaggers League Starter for 1.0.build"), "Screamheart's ShadowDaggers League Starter for 1.0");
    }

    #[test]
    fn tabela_tem_os_ids_do_pedido() {
        let t = tabela();
        assert_eq!(t["gemas"]["SupportGemMartialTempoTwo"]["en"], "Rapid Attacks II");
        assert!(t["gemas"].as_object().unwrap().len() > 700);
        assert!(t["passivas"].as_object().unwrap().len() > 1300);
    }
}
