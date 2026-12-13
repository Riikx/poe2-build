//! Aprendizado dos códigos de área do Client.txt (G2_1, G4_3…).
//!
//! Usa o mesmo evento de área do tail (sem leitura extra). Quando aparece um código de
//! campanha (`G<n>_…`) que a build não conhece, o nome da área (como está no log, em PT ou EN)
//! é procurado nas áreas da build. Se bater, o par código ↔ área vai para `aprendidos.json`;
//! se não, vai para a lista de desconhecidos (associação manual no ⚙).
//!
//! Formato de `aprendidos.json`:
//! ```json
//! { "codigos": { "G4_1": { "ato": 4, "area": "Isle of Kin", "nome": "Ilha da Família", "origem": "auto" } },
//!   "vistos": { "G1_15": "Mansão de Ogham" },
//!   "desconhecidos": { "G4_9": { "nome": "Algum Lugar", "ato_prefixo": 4 } },
//!   "ignorados": ["G4_9"] }
//! ```

use crate::i18n::trf;
use serde_json::{json, Map, Value};

pub fn norm(s: &str) -> String {
    let s = crate::itens::sem_acento(&s.to_lowercase()).replace(['\'', '’'], "");
    let mut t = s.trim();
    for art in ["the ", "a ", "o ", "as ", "os "] {
        if let Some(r) = t.strip_prefix(art) {
            t = r;
            break;
        }
    }
    t.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// "G4_1" -> Some(4). Só códigos de campanha; esconderijos, mapas etc. ficam de fora.
pub fn ato_do_prefixo(codigo: &str) -> Option<u64> {
    let r = codigo.strip_prefix('G')?;
    let (n, resto) = r.split_once('_')?;
    if resto.is_empty() {
        return None;
    }
    n.parse().ok().filter(|n| *n > 0)
}

pub fn vazio() -> Value {
    json!({"codigos": {}, "vistos": {}, "desconhecidos": {}, "ignorados": []})
}

/// Garante as quatro chaves (arquivo antigo, editado à mão ou corrompido).
pub fn normalizar(v: Value) -> Value {
    let mut o = vazio();
    for k in ["codigos", "vistos", "desconhecidos"] {
        if v[k].is_object() {
            o[k] = v[k].clone();
        }
    }
    if v["ignorados"].is_array() {
        o["ignorados"] = v["ignorados"].clone();
    }
    o
}

/// Código definido no JSON da build: (ato, área).
fn na_build(build: &Value, codigo: &str) -> Option<(u64, String)> {
    for (i, ato) in build["atos"].as_array()?.iter().enumerate() {
        if let Some(a) = ato["codigos"][codigo].as_str() {
            return Some((i as u64 + 1, a.to_string()));
        }
    }
    None
}

/// Procura o nome do log nas áreas da build. Devolve (ato, área canônica).
/// A canônica é o primeiro nome do item que tem essa área (em geral o inglês, como em
/// `codigos`); se só bater na lista de áreas do ato, fica o próprio nome.
/// Se bater em mais de um ato, prefere o do prefixo do código.
pub fn procurar(build: &Value, nome: &str, ato_prefixo: Option<u64>) -> Option<(u64, String)> {
    let alvo = norm(nome);
    if alvo.is_empty() {
        return None;
    }
    let mut achados: Vec<(u64, String)> = Vec::new();
    for (i, ato) in build["atos"].as_array()?.iter().enumerate() {
        let n = i as u64 + 1;
        let mut achou: Option<String> = None;
        'secoes: for s in ato["secoes"].as_array().into_iter().flatten() {
            for it in s["itens"].as_array().into_iter().flatten() {
                let areas: Vec<&str> = it["areas"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).collect();
                if areas.iter().any(|a| norm(a) == alvo) {
                    achou = Some(areas[0].to_string());
                    break 'secoes;
                }
            }
        }
        if achou.is_none() && ato["areas"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).any(|a| norm(a) == alvo) {
            achou = Some(nome.to_string());
        }
        if let Some(a) = achou {
            achados.push((n, a));
        }
    }
    achados.iter().find(|(n, _)| Some(*n) == ato_prefixo).or(achados.first()).cloned()
}

/// Nomes (EN/PT) do primeiro item de checklist que tem essa área.
fn areas_do_item(build: &Value, nome: &str) -> Option<Vec<String>> {
    let alvo = norm(nome);
    for ato in build["atos"].as_array()? {
        for s in ato["secoes"].as_array().into_iter().flatten() {
            for it in s["itens"].as_array().into_iter().flatten() {
                let l: Vec<String> = it["areas"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect();
                if l.iter().any(|a| norm(a) == alvo) {
                    return Some(l);
                }
            }
        }
    }
    None
}

#[derive(Debug, PartialEq)]
pub enum Resultado {
    /// fora da campanha (esconderijo, mapa…) ou sem build carregada
    Ignorado,
    /// já sabido (build ou aprendido antes): ato e área canônica
    Conhecido(u64, String),
    /// aprendido agora
    Aprendido(u64, String),
    /// nome não bate com nada (foi para a lista de desconhecidos)
    Desconhecido,
}

/// Processa uma área do log. `mudou` diz se `apr` precisa ser salvo.
pub fn processar(build: &Value, apr: &mut Value, codigo: &str, nome: &str) -> (Resultado, bool) {
    let Some(pref) = ato_do_prefixo(codigo) else { return (Resultado::Ignorado, false) };
    if build["atos"].as_array().map_or(true, |a| a.is_empty()) || nome.trim().is_empty() {
        return (Resultado::Ignorado, false);
    }
    let mut mudou = false;
    if apr["vistos"][codigo].as_str() != Some(nome) {
        apr["vistos"][codigo] = json!(nome);
        mudou = true;
    }
    // 1) aprendido antes (automático ou manual) vale mais que tudo
    if let (Some(n), Some(a)) = (apr["codigos"][codigo]["ato"].as_u64(), apr["codigos"][codigo]["area"].as_str()) {
        return (Resultado::Conhecido(n, a.to_string()), mudou);
    }
    let achado = procurar(build, nome, Some(pref));
    // 2) definido na build: vale, a menos que o nome do log aponte para outra área
    if let Some((n, a)) = na_build(build, codigo) {
        // conflito só quando o nome do log é de um item que não inclui a área da build
        let conflito = norm(nome) != norm(&a)
            && areas_do_item(build, nome).map_or(false, |l| !l.iter().any(|x| norm(x) == norm(&a)));
        if !conflito {
            return (Resultado::Conhecido(n, a), mudou);
        }
    }
    // 3) aprende pelo nome
    match achado {
        Some((n, a)) => {
            apr["codigos"][codigo] = json!({"ato": n, "area": a, "nome": nome, "origem": "auto"});
            if let Some(d) = apr["desconhecidos"].as_object_mut() {
                d.remove(codigo);
            }
            (Resultado::Aprendido(n, a), true)
        }
        None => {
            let ignorado = apr["ignorados"].as_array().into_iter().flatten().any(|c| c == codigo);
            if !ignorado && apr["desconhecidos"][codigo]["nome"].as_str() != Some(nome) {
                apr["desconhecidos"][codigo] = json!({"nome": nome, "ato_prefixo": pref});
                mudou = true;
            }
            (Resultado::Desconhecido, mudou)
        }
    }
}

/// Associação manual (um clique no ⚙).
pub fn associar(apr: &mut Value, codigo: &str, ato: u64, area: &str) {
    let nome = apr["desconhecidos"][codigo]["nome"].as_str().or(apr["vistos"][codigo].as_str()).unwrap_or(area).to_string();
    apr["codigos"][codigo] = json!({"ato": ato, "area": area, "nome": nome, "origem": "manual"});
    if let Some(d) = apr["desconhecidos"].as_object_mut() {
        d.remove(codigo);
    }
}

pub fn ignorar(apr: &mut Value, codigo: &str) {
    if let Some(d) = apr["desconhecidos"].as_object_mut() {
        d.remove(codigo);
    }
    if let Some(l) = apr["ignorados"].as_array_mut() {
        if !l.iter().any(|c| c == codigo) {
            l.push(json!(codigo));
        }
    }
}

/// `codigos` completos de cada ato (os da build + os aprendidos), prontos para colar no JSON.
pub fn exportar(build: &Value, apr: &Value) -> Value {
    let mut out = Map::new();
    let atos = build["atos"].as_array().cloned().unwrap_or_default();
    for (i, ato) in atos.iter().enumerate() {
        let n = i as u64 + 1;
        let mut c: Map<String, Value> = ato["codigos"].as_object().cloned().unwrap_or_default();
        for (k, v) in apr["codigos"].as_object().into_iter().flatten() {
            if v["ato"].as_u64() == Some(n) {
                c.insert(k.clone(), v["area"].clone());
            } else {
                c.remove(k); // aprendido em outro ato: sai deste
            }
        }
        if !c.is_empty() {
            let mut ord: Vec<_> = c.into_iter().collect();
            ord.sort_by(|a, b| ordem_codigo(&a.0).cmp(&ordem_codigo(&b.0)));
            out.insert(ato["id"].as_str().unwrap_or("?").to_string(), json!({"codigos": Map::from_iter(ord)}));
        }
    }
    Value::Object(out)
}

/// G1_2 < G1_10 < G1_13_1 < G1_town
pub fn ordem_codigo(c: &str) -> Vec<(u64, String)> {
    c.split('_').map(|p| p.trim_start_matches('G').parse::<u64>().map_or((u64::MAX, p.to_string()), |n| (n, String::new()))).collect()
}

/// Situação das suposições: códigos da build ainda não vistos (ex.: G1_15) e o prefixo de cada ato.
pub fn confirmacoes(build: &Value, apr: &Value) -> Value {
    let mut lista = Vec::new();
    // códigos definidos na build
    for (i, ato) in build["atos"].as_array().into_iter().flatten().enumerate() {
        for (cod, area) in ato["codigos"].as_object().into_iter().flatten() {
            let area = area.as_str().unwrap_or("");
            let visto = apr["vistos"][cod.as_str()].as_str();
            let (estado, texto) = match (visto, apr["codigos"][cod.as_str()]["area"].as_str()) {
                (None, _) => ("pendente", trf("codmsg.pendente", &[("cod", cod), ("area", &area)])),
                (Some(nome), Some(outra)) if norm(outra) != norm(area) => {
                    ("conflito", trf("codmsg.conflito", &[("cod", cod), ("nome", &nome), ("area", &area)]))
                }
                (Some(nome), _) => ("ok", trf("codmsg.ok", &[("cod", cod), ("area", &area), ("nome", &nome)])),
            };
            // só interessa o que é suposição ("codigos_supostos" do ato) ou deu errado
            let suposto = ato["codigos_supostos"].as_array().into_iter().flatten().any(|c| c == cod.as_str());
            if !suposto && estado != "conflito" {
                continue;
            }
            lista.push(json!({"tipo": "codigo", "ato": i + 1, "codigo": cod, "estado": estado, "texto": texto}));
        }
    }
    // prefixos: Gn_ é mesmo do Ato n?
    let natos = build["atos"].as_array().map_or(0, |a| a.len());
    for n in 1..=natos as u64 {
        let pref = format!("G{}_", n);
        let mut ok = None;
        let mut ruim = None;
        for (cod, nome) in apr["vistos"].as_object().into_iter().flatten() {
            if !cod.starts_with(&pref) {
                continue;
            }
            let ato_real = apr["codigos"][cod.as_str()]["ato"].as_u64()
                .or_else(|| na_build(build, cod).map(|x| x.0))
                .or_else(|| procurar(build, nome.as_str().unwrap_or(""), None).map(|x| x.0));
            match ato_real {
                Some(a) if a == n => ok = ok.or(Some(format!("{} = {}", cod, nome.as_str().unwrap_or("")))),
                Some(a) => ruim = ruim.or(Some(trf("codmsg.outro_ato", &[("cod", cod), ("nome", &nome.as_str().unwrap_or("")), ("a", &a)]))),
                None => {}
            }
        }
        let (estado, texto) = match (ruim, ok) {
            (Some(r), _) => ("conflito", trf("codmsg.pref_conflito", &[("pref", &pref), ("r", &r)])),
            (None, Some(o)) => ("ok", trf("codmsg.pref_ok", &[("pref", &pref), ("o", &o)])),
            (None, None) => ("pendente", trf("codmsg.pref_pendente", &[("pref", &pref), ("n", &n)])),
        };
        lista.push(json!({"tipo": "prefixo", "ato": n, "codigo": pref, "estado": estado, "texto": texto}));
    }
    Value::Array(lista)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn build() -> Value {
        json!({"atos": [
            {"id": "ato1", "areas": ["The Manor Ramparts", "Muralhas da Mansão", "Ogham Manor", "Mansão de Ogham"],
             "codigos": {"G1_14": "The Manor Ramparts", "G1_15": "Ogham Manor"}, "codigos_supostos": ["G1_15"],
             "secoes": [{"id": "rota", "tipo": "checklist", "itens": [
                {"id": "r", "texto": "x", "areas": ["The Manor Ramparts", "Muralhas da Mansão"]}]}]},
            {"id": "ato2", "areas": [], "secoes": []},
            {"id": "ato3", "areas": [], "secoes": []},
            {"id": "ato4", "areas": ["Kingsmarch", "Isle of Kin", "Ilha da Família"],
             "secoes": [{"id": "rota", "tipo": "checklist", "itens": [
                {"id": "isle", "texto": "x", "areas": ["Isle of Kin", "Ilha da Família"]}]}]},
            {"id": "ato5", "areas": ["Oriath Harbour", "Porto de Oriath"],
             "secoes": [{"id": "rota", "tipo": "checklist", "itens": [
                {"id": "o", "texto": "x", "areas": ["Oriath Harbour", "Porto de Oriath"]}]}]},
            {"id": "ato6", "areas": [], "secoes": []}
        ]})
    }

    #[test]
    fn ordena_codigos_pelo_numero() {
        let mut v = vec!["G1_town", "G1_13_1", "G1_11", "G1_2", "G1_13_2"];
        v.sort_by_key(|c| ordem_codigo(c));
        assert_eq!(v, ["G1_2", "G1_11", "G1_13_1", "G1_13_2", "G1_town"]);
    }

    #[test]
    fn normaliza_nomes() {
        assert_eq!(norm("As Muralhas da Mansão"), "muralhas da mansao");
        assert_eq!(norm("Journey's End"), "journeys end");
        assert_eq!(ato_do_prefixo("G4_1"), Some(4));
        assert_eq!(ato_do_prefixo("G1_town"), Some(1));
        assert_eq!(ato_do_prefixo("HideoutFelled"), None);
        assert_eq!(ato_do_prefixo("Conquerors_ForestCamp"), None);
    }

    #[test]
    fn aprende_pelo_nome_em_portugues_e_usa_depois() {
        let b = build();
        let mut a = vazio();
        let (r, mudou) = processar(&b, &mut a, "G4_1", "Ilha da Família");
        assert_eq!(r, Resultado::Aprendido(4, "Isle of Kin".into()));
        assert!(mudou);
        assert_eq!(a["codigos"]["G4_1"]["area"], "Isle of Kin");
        // segunda vez: já conhecido, nada a salvar
        let (r, mudou) = processar(&b, &mut a, "G4_1", "Ilha da Família");
        assert_eq!(r, Resultado::Conhecido(4, "Isle of Kin".into()));
        assert!(!mudou);
    }

    #[test]
    fn prefixo_errado_vale_o_nome() {
        // se o Ato 5 do jogo usar G6_, o nome manda: fica no Ato 5 e o prefixo G6_ aparece em conflito
        let b = build();
        let mut a = vazio();
        assert_eq!(processar(&b, &mut a, "G6_1", "Porto de Oriath").0, Resultado::Aprendido(5, "Oriath Harbour".into()));
        let c = confirmacoes(&b, &a);
        let g6 = c.as_array().unwrap().iter().find(|x| x["codigo"] == "G6_").unwrap();
        assert_eq!(g6["estado"], "conflito");
    }

    #[test]
    fn desconhecido_vai_para_a_lista_e_associa_manual() {
        let b = build();
        let mut a = vazio();
        assert_eq!(processar(&b, &mut a, "G4_9", "Lugar Estranho"), (Resultado::Desconhecido, true));
        assert_eq!(a["desconhecidos"]["G4_9"]["nome"], "Lugar Estranho");
        associar(&mut a, "G4_9", 4, "Kingsmarch");
        assert!(a["desconhecidos"].get("G4_9").is_none());
        assert_eq!(processar(&b, &mut a, "G4_9", "Lugar Estranho").0, Resultado::Conhecido(4, "Kingsmarch".into()));
        // ignorar some com ele da lista e não volta
        assert_eq!(processar(&b, &mut a, "G4_8", "Outro").0, Resultado::Desconhecido);
        ignorar(&mut a, "G4_8");
        processar(&b, &mut a, "G4_8", "Outro");
        assert!(a["desconhecidos"].get("G4_8").is_none());
    }

    #[test]
    fn fora_da_campanha_e_sem_build_nao_aprende() {
        let mut a = vazio();
        assert_eq!(processar(&build(), &mut a, "HideoutFelled", "Esconderijo"), (Resultado::Ignorado, false));
        assert_eq!(processar(&Value::Null, &mut a, "G4_1", "Ilha da Família"), (Resultado::Ignorado, false));
        assert_eq!(a, vazio());
    }

    #[test]
    fn confirma_g1_15_e_prefixos() {
        let b = build();
        let mut a = vazio();
        let estado = |a: &Value, cod: &str| confirmacoes(&b, a).as_array().unwrap().iter().find(|x| x["codigo"] == cod).unwrap()["estado"].clone();
        assert_eq!(estado(&a, "G1_15"), "pendente");
        assert_eq!(estado(&a, "G4_"), "pendente");
        assert_eq!(processar(&b, &mut a, "G1_15", "Mansão de Ogham").0, Resultado::Conhecido(1, "Ogham Manor".into()));
        processar(&b, &mut a, "G4_1", "Ilha da Família");
        assert_eq!(estado(&a, "G1_15"), "ok");
        assert_eq!(estado(&a, "G1_"), "ok");
        assert_eq!(estado(&a, "G4_"), "ok");
    }

    #[test]
    fn codigo_da_build_com_nome_de_outra_area_e_corrigido() {
        // suposição errada: G1_15 na verdade é As Muralhas da Mansão
        let b = build();
        let mut a = vazio();
        assert_eq!(processar(&b, &mut a, "G1_15", "As Muralhas da Mansão").0, Resultado::Aprendido(1, "The Manor Ramparts".into()));
        let c = confirmacoes(&b, &a);
        assert_eq!(c.as_array().unwrap().iter().find(|x| x["codigo"] == "G1_15").unwrap()["estado"], "conflito");
    }

    #[test]
    fn exporta_codigos_por_ato_juntando_com_os_da_build() {
        let b = build();
        let mut a = vazio();
        processar(&b, &mut a, "G4_1", "Ilha da Família");
        processar(&b, &mut a, "G1_15", "As Muralhas da Mansão");
        let e = exportar(&b, &a);
        assert_eq!(e["ato4"]["codigos"]["G4_1"], "Isle of Kin");
        assert_eq!(e["ato1"]["codigos"]["G1_14"], "The Manor Ramparts");
        assert_eq!(e["ato1"]["codigos"]["G1_15"], "The Manor Ramparts");
        assert!(e.get("ato2").is_none());
        let ks: Vec<_> = e["ato1"]["codigos"].as_object().unwrap().keys().cloned().collect();
        assert_eq!(ks, ["G1_14", "G1_15"]);
    }
}
