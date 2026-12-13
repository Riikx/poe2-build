//! Conteúdo das abas automáticas do overlay (Inventário e Gemas). Código puro, testado no fim.

use crate::itens::{self, Contexto, Item, Pesos};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// (id, ícone, espaço usado nos pesos); o nome vem de "espaco.<id>" no arquivo de idioma
const LINHAS: [(&str, &str, &str); 13] = [
    ("arma", "Dagger", "arma"),
    ("mao2", "Shield", "mao2"),
    ("elmo", "Helmet", "elmo"),
    ("corpo", "Body Armour", "corpo"),
    ("luvas", "Gloves", "luvas"),
    ("botas", "Boots", "botas"),
    ("anel1", "Ring", "anel"),
    ("anel2", "Ring", "anel"),
    ("amuleto", "Amulet", "amuleto"),
    ("cinto", "Belt", "cinto"),
    ("set2", "Talisman", ""),
    ("charms", "Ruby Charm", ""),
    ("frascos", "Life Flask", ""),
];

fn total(eq: &HashMap<String, Item>, chave: &str, ctx: &Contexto) -> f64 {
    eq.values().map(|i| i.stats.get(chave).copied().unwrap_or(0.0)).sum::<f64>() + ctx.extra.get(chave).copied().unwrap_or(0.0)
}

/// Os 2–3 atributos mais importantes para o espaço, pelos pesos da build.
/// Resistências só entram se ainda estiverem abaixo do teto, e vêm juntas ("res. fogo/frio").
pub fn procure(espaco: &str, p: &Pesos, eq: &HashMap<String, Item>, ctx: &Contexto) -> Vec<String> {
    let mut cand: Vec<(f64, bool, usize, String)> = Vec::new();
    let mut res: Vec<(f64, String)> = Vec::new();
    for (i, s) in p.stats.iter().enumerate() {
        if !s.espacos.as_ref().map_or(true, |e| e.iter().any(|x| x == espaco)) {
            continue;
        }
        // na arma só vale o que a build lista para ela (defesas e resistências não aparecem em armas)
        if espaco == "arma" && s.espacos.is_none() {
            continue;
        }
        let w = p.peso_de(s, ctx.nivel);
        if w <= 0.0 {
            continue;
        }
        if let Some(t) = s.teto {
            if espaco == "arma" || total(eq, &s.chave, ctx) >= t {
                continue;
            }
            res.push((w, crate::i18n::tr_ou(&format!("elem.{}", s.chave), s.rotulo.trim_start_matches("res. "))));
            continue;
        }
        cand.push((w, s.espacos.is_some(), i, itens::rotulo(s)));
    }
    if let Some(wmax) = res.iter().map(|r| r.0).reduce(f64::max) {
        let nomes: Vec<String> = res.iter().filter(|r| r.0 == wmax).map(|r| r.1.clone()).collect();
        cand.push((wmax, false, usize::MAX / 2, crate::i18n::trf("stat.res_varias", &[("lista", &nomes.join("/"))])));
    }
    cand.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    cand.into_iter().take(3).map(|c| c.3).collect()
}

/// Dicas da build (seção equipamento) que citam algum destes ícones.
fn dicas(build: &Value, icones: &[&str]) -> Vec<Value> {
    build["equipamento"]["grupos"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["itens"].as_array().into_iter().flatten())
        .filter(|it| it["icones"].as_array().is_some_and(|ic| ic.iter().any(|x| icones.contains(&x.as_str().unwrap_or("")))))
        .map(|it| it["texto"].clone()) // PT/EN: a interface escolhe
        .collect()
}

fn dica(build: &Value, icones: &[&str]) -> Option<Value> {
    dicas(build, icones).into_iter().next()
}

pub fn inventario(build: &Value, p: &Pesos, eq: &HashMap<String, Item>, ctx: &Contexto) -> Value {
    let mut linhas = Vec::new();
    let mut notas: Vec<(String, f64)> = Vec::new();
    for (id, icone, espaco) in LINHAS {
        let nome = itens::nome_espaco(id);
        if espaco.is_empty() {
            let ics: &[&str] = match id {
                "charms" => &["Ruby Charm", "Sapphire Charm", "Topaz Charm"],
                "set2" => &["Talisman"],
                _ => &["Life Flask", "Mana Flask"],
            };
            linhas.push(json!({"id": id, "nome": nome, "icone": icone, "item": null, "nota": null, "procure": [], "dica": dica(build, ics), "dicas": dicas(build, ics), "comparavel": false}));
            continue;
        }
        let it = eq.get(id);
        let nota = it.map(|i| (itens::nota(i, eq, id, p, ctx) * 10.0).round() / 10.0);
        if let Some(n) = nota {
            notas.push((id.to_string(), n));
        }
        linhas.push(json!({
            "id": id, "nome": nome, "icone": icone,
            "item": it.map(|i| json!({"nome": i.nome, "base": i.base, "raridade": i.raridade})),
            "nota": nota, "procure": procure(espaco, p, eq, ctx), "comparavel": true,
            "dicas": dicas(build, &[icone]),
        }));
    }
    // espaço mais fraco: a menor nota entre os equipados (só quando há o que comparar)
    let fraco = (notas.len() >= 2).then(|| notas.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0.clone())).flatten();
    for l in &mut linhas {
        l["fraco"] = json!(fraco.as_deref() == l["id"].as_str());
    }
    let res: Vec<Value> = p
        .stats
        .iter()
        .filter_map(|s| s.teto.map(|t| (s, t)))
        .map(|(s, t)| {
            let v = total(eq, &s.chave, ctx);
            json!({"chave": s.chave, "rotulo": itens::rotulo(s), "valor": v, "teto": t, "abaixo": v < t})
        })
        .collect();
    // próximas melhorias: o mais fraco, depois espaços vazios (na ordem do boneco), depois as menores notas
    let mut melhorias: Vec<Value> = Vec::new();
    let comp: Vec<&Value> = linhas.iter().filter(|l| l["comparavel"] == true).collect();
    let mut add = |l: &Value, motivo: &str| {
        if melhorias.len() < 3 && !melhorias.iter().any(|m| m["id"] == l["id"]) {
            melhorias.push(json!({"id": l["id"], "nome": l["nome"], "icone": l["icone"], "motivo": motivo, "procure": l["procure"], "nota": l["nota"]}));
        }
    };
    if let Some(f) = comp.iter().find(|l| l["fraco"] == true) {
        add(f, &crate::i18n::tr("inv.mais_fraco"));
    }
    for l in comp.iter().filter(|l| l["item"].is_null()) {
        add(l, &crate::i18n::tr("inv.sem_item"));
    }
    let mut cheios: Vec<&&Value> = comp.iter().filter(|l| !l["item"].is_null()).collect();
    cheios.sort_by(|a, b| a["nota"].as_f64().unwrap_or(0.0).total_cmp(&b["nota"].as_f64().unwrap_or(0.0)));
    for l in cheios {
        add(l, &crate::i18n::tr("inv.nota_baixa"));
    }
    json!({"linhas": linhas, "fraco": fraco, "resistencias": res, "equipados": eq.len(), "melhorias": melhorias})
}

// ------------------------------------------------------------------ recompensas permanentes

/// (chave, rótulo, frases que vêm logo depois do número, é porcentagem)
const RECOMPENSAS: [(&str, &str, &[&str], bool); 9] = [
    ("espirito", "Espírito", &["de Espírito"], false),
    ("set", "Pontos de passiva de set de armas", &["pontos de passiva de set de armas", "pontos de set de armas"], false),
    ("asc", "Pontos de ascendência", &["pontos de ascendência"], false),
    ("vida", "Vida máxima", &["de Vida máxima"], false),
    ("vida_pct", "Vida máxima (%)", &["de Vida máxima"], true),
    ("mana_pct", "Mana máxima (%)", &["de Mana máxima"], true),
    ("res_frio", "Resistência a Frio", &["Resistência a Frio"], true),
    ("res_raio", "Resistência a Raio", &["Resistência a Raio"], true),
    ("res_fogo", "Resistência a Fogo", &["Resistência a Fogo"], true),
];

/// Número logo antes de `frase` na parte da recompensa (antes do ":"): "+30 de Espírito" -> 30.
fn valor(texto: &str, frase: &str, pct: bool) -> Option<f64> {
    let premio = texto.split(':').next().unwrap_or(texto);
    let i = premio.find(frase)?;
    let antes = premio[..i].trim_end();
    let antes = antes.strip_suffix(" de").unwrap_or(antes).trim_end();
    let tem_pct = antes.ends_with('%');
    if tem_pct != pct {
        return None;
    }
    let antes = antes.trim_end_matches('%');
    let dig: String = antes.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    dig.parse().ok()
}

/// Soma as recompensas permanentes das checklists (seções "permanentes" de cada ato).
pub fn recompensas(build: &Value, checks: &HashSet<String>) -> Value {
    let mut out = serde_json::Map::new();
    for (chave, rotulo, frases, pct) in RECOMPENSAS {
        let mut itens = Vec::new();
        let (mut obtido, mut total) = (0.0, 0.0);
        for (ai, ato) in build["atos"].as_array().into_iter().flatten().enumerate() {
            for sec in ato["secoes"].as_array().into_iter().flatten().filter(|s| s["id"] == "permanentes") {
                for it in sec["itens"].as_array().into_iter().flatten() {
                    let t = crate::i18n::texto_pt(&it["texto"]);
                    let Some(v) = frases.iter().find_map(|f| valor(t, f, pct)) else { continue };
                    let k = format!("{}/{}/{}", ato["id"].as_str().unwrap_or(""), sec["id"].as_str().unwrap_or(""), it["id"].as_str().unwrap_or(""));
                    let feito = checks.contains(&k);
                    total += v;
                    if feito {
                        obtido += v;
                    }
                    itens.push(json!({"k": k, "ato": ai + 1, "texto": it["texto"], "valor": v, "feito": feito, "areas": it["areas"]}));
                }
            }
        }
        out.insert(chave.into(), json!({"rotulo": rotulo, "obtido": obtido, "total": total, "pct": pct, "itens": itens}));
    }
    Value::Object(out)
}

// ------------------------------------------------------------------ gemas

fn nivel_de(build: &Value, nome: &str) -> u64 {
    build["gemas"]["niveis"][nome].as_u64().unwrap_or(1)
}

fn vazio(s: &str) -> bool {
    s.trim().is_empty() || s.trim_start().starts_with('(')
}

/// Ordem de montar as habilidades: `gemas.ordem_leveling`, e depois o resto por nível.
pub fn ordem(build: &Value) -> Vec<String> {
    let hab: Vec<String> = build["gemas"]["habilidades"].as_array().into_iter().flatten().filter_map(|h| h["nome"].as_str().map(String::from)).collect();
    let mut v: Vec<String> = build["gemas"]["ordem_leveling"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(String::from))
        .filter(|n| hab.contains(n))
        .collect();
    let mut resto: Vec<(u64, usize, String)> = hab.iter().enumerate().filter(|(_, n)| !v.contains(n)).map(|(i, n)| (nivel_de(build, n), i, n.clone())).collect();
    resto.sort();
    v.extend(resto.into_iter().map(|r| r.2));
    v
}

pub fn plano_gemas(build: &Value, nivel: u64, pegas: &HashSet<String>) -> Value {
    let g = &build["gemas"];
    let hab: HashMap<String, &Value> = g["habilidades"].as_array().into_iter().flatten().filter_map(|h| Some((h["nome"].as_str()?.to_string(), h))).collect();
    let ordem = ordem(build);

    // próximo nível que libera alguma gema (habilidade ou suporte)
    let mut todos: Vec<String> = ordem.clone();
    for n in &ordem {
        for s in hab[n]["suportes"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            if !vazio(s) && !todos.iter().any(|t| t == s) {
                todos.push(s.to_string());
            }
        }
    }
    let prox_nivel = todos.iter().map(|n| nivel_de(build, n)).filter(|l| *l > nivel).min();
    let prox_nomes: Vec<String> = todos.iter().filter(|n| Some(nivel_de(build, n)) == prox_nivel).cloned().collect();

    let mut grupos: HashMap<&str, Vec<Value>> = HashMap::from([("ja", vec![]), ("proxima", vec![]), ("depois", vec![])]);
    for n in &ordem {
        let h = hab[n];
        let nv = nivel_de(build, n);
        let sup: Vec<Value> = h["suportes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str())
            .map(|s| if vazio(s) { json!({"nome": s, "vazio": true}) } else { json!({"nome": s, "nivel": nivel_de(build, s), "liberada": nivel_de(build, s) <= nivel, "pega": pegas.contains(s)}) })
            .collect();
        let e = json!({"nome": n, "set": h["set"], "nivel": nv, "liberada": nv <= nivel, "pega": pegas.contains(n), "suportes": sup});
        let k = if nv <= nivel { "ja" } else if Some(nv) == prox_nivel { "proxima" } else { "depois" };
        grupos.get_mut(k).unwrap().push(e);
    }

    // próxima Uncut: a primeira na ordem que ainda não foi pega (de preferência já liberada)
    let escolher = |lista: &[String]| -> Option<Value> {
        let livres: Vec<&String> = lista.iter().filter(|n| !pegas.contains(*n)).collect();
        let n = livres.iter().find(|n| nivel_de(build, n) <= nivel).or(livres.first())?;
        Some(json!({"nome": n, "nivel": nivel_de(build, n), "liberada": nivel_de(build, n) <= nivel}))
    };
    let suportes: Vec<String> = todos.iter().filter(|n| !hab.contains_key(*n)).cloned().collect();
    let espirito: Vec<String> = g["espirito"].as_array().into_iter().flatten().filter_map(|e| e["nome"].as_str().map(String::from)).collect();
    json!({
        "nivel": nivel,
        "grupos": grupos,
        "proxima": prox_nivel.map(|l| json!({"nivel": l, "nomes": prox_nomes})),
        "uncut": {"skill": escolher(&ordem), "suporte": escolher(&suportes), "espirito": escolher(&espirito)},
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn recompensas_somam_pelas_checklists() {
        let b = build();
        let nada = recompensas(&b, &HashSet::new());
        assert_eq!(nada["espirito"]["total"], 100.0, "Freythorn 30 + Azak Bog 30 + Cripta 40");
        assert_eq!(nada["espirito"]["obtido"], 0.0);
        assert_eq!(nada["set"]["total"], 24.0, "2 por recompensa, 2 por ato");
        assert_eq!(nada["asc"]["total"], 4.0, "Sekhemas + Chaos");
        assert_eq!(nada["vida"]["total"], 20.0);
        assert_eq!(nada["vida_pct"]["total"], 5.0);
        assert_eq!(nada["res_frio"]["total"], 10.0);
        assert_eq!(nada["res_raio"]["total"], 10.0, "a tatuagem (escolha) não entra");
        assert_eq!(nada["res_fogo"]["total"], 10.0);
        let feitos: HashSet<String> = ["ato1/permanentes/kingmists", "ato1/permanentes/beira", "ato1/permanentes/una"].iter().map(|s| s.to_string()).collect();
        let r = recompensas(&b, &feitos);
        assert_eq!(r["espirito"]["obtido"], 30.0);
        assert_eq!(r["res_frio"]["obtido"], 10.0);
        assert_eq!(r["set"]["obtido"], 2.0);
    }

    #[test]
    fn etapas_de_gemas_citam_gemas_da_build() {
        let b = build();
        let et = b["etapas"].as_array().unwrap();
        let ids: Vec<&str> = et.iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["atos-1-2", "atos-2-3", "atos-3-4", "atos-4-5"]);
        for e in et {
            for g in e["gemas"].as_array().unwrap() {
                let n = g["nome"].as_str().unwrap();
                assert!(b["nomes"][n].is_object(), "{n} sem nome PT/EN");
                for s in g["suportes"].as_array().unwrap() {
                    assert!(b["nomes"][s.as_str().unwrap()].is_object(), "{s} sem nome PT/EN");
                }
            }
            for n in e["notaveis_arvore_em_ordem"].as_array().unwrap() {
                assert!(b["nomes"][n.as_str().unwrap()].is_object(), "{n}");
            }
        }
        // Herald of Ash só nos Atos 3-4
        let tem = |i: usize| et[i]["gemas"].as_array().unwrap().iter().any(|g| g["nome"] == "Herald of Ash");
        assert!(!tem(0) && !tem(1) && tem(2) && !tem(3));
        // notáveis só crescem de uma etapa para a outra
        let n: Vec<usize> = et.iter().map(|e| e["notaveis_arvore_em_ordem"].as_array().unwrap().len()).collect();
        assert_eq!(n, [11, 15, 23, 27]);
    }

    #[test]
    fn melhorias_e_set2() {
        let b = build();
        let p = Pesos::de_json(&b["pesosItens"]);
        let ctx = Contexto { nivel: 14, ..Default::default() };
        let v = inventario(&b, &p, &HashMap::new(), &ctx);
        let m = v["melhorias"].as_array().unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m[0]["motivo"], "sem item marcado");
        let s2 = v["linhas"].as_array().unwrap().iter().find(|l| l["id"] == "set2").unwrap();
        assert!(crate::i18n::texto_pt(&s2["dica"]).contains("Talism"));
        let anel = v["linhas"].as_array().unwrap().iter().find(|l| l["id"] == "anel1").unwrap();
        assert!(!anel["dicas"].as_array().unwrap().is_empty(), "dicas da build para anel");
    }

    fn build() -> Value {
        serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap()
    }

    fn item(espaco: &str, stats: &[(&str, f64)]) -> Item {
        Item { espaco: espaco.into(), nome: format!("item {espaco}"), stats: stats.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..Default::default() }
    }

    #[test]
    fn procure_usa_os_pesos_e_resistencias_que_faltam() {
        let b = build();
        let p = Pesos::de_json(&b["pesosItens"]);
        let ctx = Contexto { nivel: 14, ..Default::default() };
        let mut eq = HashMap::new();
        // botas: velocidade de movimento primeiro (específica do espaço), depois resistências
        let v = procure("botas", &p, &eq, &ctx);
        assert_eq!(v[0], "velocidade de movimento", "{v:?}");
        assert!(v[1].starts_with("res. "), "{v:?}");
        // anel: dano físico plano (muito alto) antes de tudo
        assert_eq!(procure("anel", &p, &eq, &ctx)[0], "dano físico plano");
        // arma: DPS físico, nunca resistência
        let a = procure("arma", &p, &eq, &ctx);
        assert_eq!(a[0], "DPS físico");
        assert!(a.iter().all(|x| !x.starts_with("res.") && x != "armadura"), "{a:?}");
        // fogo no teto: some da lista de resistências
        eq.insert("corpo".into(), item("corpo", &[("res_fogo", 75.0)]));
        let v = procure("botas", &p, &eq, &ctx);
        let r = v.iter().find(|x| x.starts_with("res.")).unwrap();
        assert!(!r.contains("fogo"), "{r}");
        assert!(v.len() <= 3);
    }

    #[test]
    fn inventario_marca_o_mais_fraco_e_resistencias_baixas() {
        let b = build();
        let p = Pesos::de_json(&b["pesosItens"]);
        let ctx = Contexto { nivel: 14, ..Default::default() };
        let mut eq = HashMap::new();
        eq.insert("anel1".to_string(), item("anel", &[("fis_plano", 10.0), ("res_fogo", 30.0)]));
        eq.insert("botas".to_string(), item("botas", &[("vida", 20.0)]));
        let v = inventario(&b, &p, &eq, &ctx);
        assert_eq!(v["fraco"], "botas");
        let linhas = v["linhas"].as_array().unwrap();
        assert_eq!(linhas.len(), 13);
        let botas = linhas.iter().find(|l| l["id"] == "botas").unwrap();
        assert_eq!(botas["fraco"], true);
        assert!(botas["item"].is_object());
        let elmo = linhas.iter().find(|l| l["id"] == "elmo").unwrap();
        assert!(elmo["item"].is_null(), "sem item marcado");
        let charms = linhas.iter().find(|l| l["id"] == "charms").unwrap();
        assert!(crate::i18n::texto_pt(&charms["dica"]).contains("Charms"));
        let fogo = v["resistencias"].as_array().unwrap().iter().find(|r| r["chave"] == "res_fogo").unwrap();
        assert_eq!(fogo["valor"], 30.0);
        assert_eq!(fogo["abaixo"], true);
    }

    #[test]
    fn plano_de_gemas_por_nivel_e_proxima_uncut() {
        let b = build();
        let nada = HashSet::new();
        let v = plano_gemas(&b, 2, &nada);
        let nomes = |k: &str| -> Vec<String> { v["grupos"][k].as_array().unwrap().iter().map(|e| e["nome"].as_str().unwrap().to_string()).collect() };
        // ordem do leveling da build: Shroud, depois Viper Strike…
        assert_eq!(&nomes("ja")[..2], ["Shroud", "Viper Strike"]);
        assert!(nomes("proxima").contains(&"Blade of Night".to_string()), "nível 3 é o próximo: {:?}", nomes("proxima"));
        assert_eq!(v["proxima"]["nivel"], 3);
        assert!(nomes("depois").contains(&"Eclipse".to_string()));
        assert_eq!(v["uncut"]["skill"]["nome"], "Shroud");
        // pegou Shroud: a próxima é Viper Strike
        let pegas: HashSet<String> = ["Shroud".to_string()].into();
        let v = plano_gemas(&b, 2, &pegas);
        assert_eq!(v["uncut"]["skill"]["nome"], "Viper Strike");
        // suporte: na ordem dos suportes das habilidades montadas primeiro
        assert!(v["uncut"]["suporte"]["nome"].is_string());
        assert_eq!(v["uncut"]["espirito"]["nome"], "Wind Dancer");
        // Shroud: suportes vindos das etapas do guia (o espaço vazio de antes foi preenchido)
        let shroud = v["grupos"]["ja"].as_array().unwrap().iter().find(|e| e["nome"] == "Shroud").unwrap();
        assert!(shroud["suportes"].as_array().unwrap().iter().any(|s| s["nome"] == "Conceal"));
    }
}
