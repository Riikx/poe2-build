//! Textos da interface que saem do Rust (seta de itens, avisos, mensagens do log…).
//! Vêm dos mesmos arquivos da interface: ui/i18n/pt-BR.json e ui/i18n/en.json.
//! O idioma do app só muda o que é MOSTRADO; a leitura do jogo (Client.txt, Ctrl+C, OCR)
//! continua reconhecendo português e inglês em qualquer modo.

use serde_json::Value;
use std::sync::atomic::AtomicBool;
#[cfg(not(test))]
use std::sync::atomic::Ordering;
use std::sync::OnceLock;

static EN: AtomicBool = AtomicBool::new(false);

fn tabela(en: bool) -> &'static Value {
    static PT: OnceLock<Value> = OnceLock::new();
    static ENG: OnceLock<Value> = OnceLock::new();
    if en {
        ENG.get_or_init(|| serde_json::from_str(include_str!("../../ui/i18n/en.json")).unwrap_or(Value::Null))
    } else {
        PT.get_or_init(|| serde_json::from_str(include_str!("../../ui/i18n/pt-BR.json")).unwrap_or(Value::Null))
    }
}

/// Modos: "pt", "en", "misto" (padrão), "misto_trad". Só "en" põe a interface em inglês.
#[cfg(not(test))]
pub fn definir(modo: &str) {
    EN.store(modo == "en", Ordering::Relaxed);
}

#[cfg(not(test))]
pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

// nos testes o idioma vale só para a thread do teste (os testes rodam em paralelo)
#[cfg(test)]
thread_local!(static EN_T: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
#[cfg(test)]
pub fn definir(modo: &str) {
    let _ = &EN;
    EN_T.with(|c| c.set(modo == "en"));
}
#[cfg(test)]
pub fn en() -> bool {
    EN_T.with(|c| c.get())
}

/// Texto da build: "texto" ou { "pt": "...", "en": "..." }. O Rust só INTERPRETA o texto
/// (recompensas, falas de NPC), sempre pelo português; quem mostra é a interface.
pub fn texto_pt(v: &Value) -> &str {
    v.as_str().or_else(|| v["pt"].as_str()).unwrap_or("")
}

/// Texto da chave no idioma atual; cai para o português e, por fim, para a própria chave.
pub fn tr(k: &str) -> String {
    tr_ou(k, k)
}

/// Como `tr`, mas com um texto de reserva se a chave não existir (ex.: rótulo vindo da build).
pub fn tr_ou(k: &str, reserva: &str) -> String {
    tabela(en())[k].as_str().or_else(|| tabela(false)[k].as_str()).unwrap_or(reserva).to_string()
}

/// Texto com variáveis: "{nome}" é trocado pelo valor dado.
pub fn trf(k: &str, vars: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut s = tr(k);
    for (n, v) in vars {
        s = s.replace(&format!("{{{n}}}"), &v.to_string());
    }
    s
}

#[cfg(test)]
pub fn chaves(en: bool) -> Vec<String> {
    tabela(en).as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

#[cfg(test)]
pub fn texto(en: bool, k: &str) -> Option<String> {
    tabela(en)[k].as_str().map(String::from)
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::collections::BTreeSet;

    const FONTES: [&str; 8] = [
        include_str!("abas.rs"),
        include_str!("clip.rs"),
        include_str!("codigos.rs"),
        include_str!("itens.rs"),
        include_str!("logwatch.rs"),
        include_str!("main.rs"),
        include_str!("ocr.rs"),
        include_str!("paineis.rs"),
    ];

    #[test]
    fn portugues_e_ingles_tem_as_mesmas_chaves() {
        let pt: BTreeSet<String> = chaves(false).into_iter().collect();
        let en: BTreeSet<String> = chaves(true).into_iter().collect();
        assert!(pt.len() > 300, "{}", pt.len());
        assert_eq!(pt.difference(&en).collect::<Vec<_>>(), Vec::<&String>::new(), "faltam no en.json");
        assert_eq!(en.difference(&pt).collect::<Vec<_>>(), Vec::<&String>::new(), "faltam no pt-BR.json");
        for k in &pt {
            assert!(!texto(true, k).unwrap().is_empty() && !texto(false, k).unwrap().is_empty(), "{k} vazio");
        }
    }

    /// Toda chave literal usada no Rust ("seta.vazio", "logmsg.lendo"…) existe nos arquivos.
    #[test]
    fn chaves_usadas_no_rust_existem() {
        let pt: BTreeSet<String> = chaves(false).into_iter().collect();
        let prefixos = ["seta.", "codmsg.", "logmsg.", "aviso.", "ocrmsg.", "calmsg.", "inv.", "stat.res_varias", "attr."];
        let mut usadas = 0;
        for f in FONTES {
            for parte in f.split('"').skip(1).step_by(2) {
                if prefixos.iter().any(|p| parte.starts_with(p)) && !parte.contains(' ') && !parte.contains('{') {
                    usadas += 1;
                    assert!(pt.contains(parte), "chave {parte} não existe");
                }
            }
        }
        assert!(usadas > 30, "{usadas}");
        // nomes dos espaços e stats da build
        for e in crate::itens::ESPACOS {
            assert!(pt.contains(&format!("espaco.{e}")));
        }
        let b: Value = serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap();
        for k in b["pesosItens"]["stats"].as_object().unwrap().keys() {
            assert!(pt.contains(&format!("stat.{k}")), "stat.{k}");
        }
    }

    #[test]
    fn troca_de_idioma_vale_na_hora() {
        definir("misto");
        assert_eq!(tr("seta.copie"), "Copie um item primeiro (Ctrl+C)");
        definir("en");
        assert_eq!(tr("seta.copie"), "Copy an item first (Ctrl+C)");
        assert_eq!(trf("seta.vazio", &[("espaco", &crate::itens::nome_espaco("botas"))]), "Boots: nothing equipped");
        definir("misto_trad");
        assert_eq!(crate::itens::nome_espaco("botas"), "Botas");
        definir("pt");
        assert_eq!(trf("logmsg.erro", &[("e", &"x")]), "Não consegui ler o Client.txt: x");
        assert_eq!(tr_ou("nao.existe", "reserva"), "reserva");
    }

    fn build() -> Value {
        serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap()
    }

    /// Visita os textos da build (o que a interface mostra), fora de "nomes"/"icones"/"pesosItens".
    fn textos(v: &Value, chave: &str, f: &mut dyn FnMut(&str, &Value)) {
        const TEXTO: [&str; 23] = ["dicas", "pendente", "pontos", "alerta", "defesas", "texto", "itens", "nota", "titulo", "faltando", "descricao", "quando", "funcao", "nota_descricoes", "nota_etapas", "nota_habilidades", "nota_niveis", "nota_ordem", "nota_npcs", "fontes", "resumo", "subtitulo", "mecanica"];
        match v {
            Value::Object(o) if o.contains_key("pt") => f(chave, v),
            Value::Object(o) => {
                for (k, x) in o {
                    if !["nomes", "icones", "pesosItens", "npcs"].contains(&k.as_str()) {
                        textos(x, k, f);
                    }
                }
            }
            Value::Array(a) => a.iter().for_each(|x| textos(x, chave, f)),
            Value::String(_) if TEXTO.contains(&chave) => f(chave, v),
            _ => {}
        }
    }

    fn marcas(s: &str) -> Vec<String> {
        let mut m: Vec<String> = s.split("{{").skip(1).filter_map(|p| p.split("}}").next()).map(String::from).collect();
        m.extend(s.split("[[").skip(1).filter_map(|p| p.split("]]").next()).map(String::from));
        m.sort();
        m
    }

    /// 1) Todo texto da build tem português e inglês, com os mesmos nomes do jogo marcados.
    #[test]
    fn textos_da_build_tem_portugues_e_ingles() {
        let b = build();
        let (mut n, mut ruins) = (0, Vec::new());
        textos(&b, "", &mut |k, v| {
            if k == "pontos" && v.is_string() {
                return; // "1–2" (pontos de ascendência) não é texto
            }
            n += 1;
            let (pt, en) = (v["pt"].as_str().unwrap_or(""), v["en"].as_str().unwrap_or(""));
            if pt.is_empty() || en.is_empty() || marcas(pt) != marcas(en) {
                ruins.push(format!("{k}: {v}"));
            }
        });
        assert!(n >= 300, "{n}"); // + pesosItens.nota, conferida abaixo (1.7.0: as etapas antigas saíram)
        assert!(ruins.is_empty(), "sem par pt/en ou nomes diferentes:\n{}", ruins.join("\n"));
        assert!(texto_pt(&b["pesosItens"]["nota"]).contains("DPS"));
        assert!(b["pesosItens"]["nota"]["en"].as_str().is_some());
    }

    /// 2) Concordância: em português, nenhum nome do jogo vem logo depois de artigo ou de
    /// preposição com artigo (o nome muda de gênero conforme o idioma escolhido).
    #[test]
    fn nomes_do_jogo_sem_artigo_antes() {
        const ARTIGOS: [&str; 22] = ["o", "os", "as", "do", "da", "dos", "das", "no", "na", "nos", "nas", "ao", "à", "aos", "às", "pelo", "pela", "pelos", "pelas", "um", "uma", "numa"];
        let b = build();
        let mut ruins = Vec::new();
        textos(&b, "", &mut |_, v| {
            let pt = texto_pt(v);
            for marca in ["{{", "[["] {
                let mut resto = pt;
                while let Some(i) = resto.find(marca) {
                    let antes = resto[..i].trim_end_matches("**").trim_end();
                    let palavra = antes.rsplit([' ', '(', '\n']).next().unwrap_or("").to_lowercase();
                    if ARTIGOS.contains(&palavra.as_str()) {
                        ruins.push(format!("“{palavra} {}…” em: {pt}", &resto[i..(i + 20).min(resto.len())].chars().take(18).collect::<String>()));
                    }
                    resto = &resto[i + 2..];
                }
            }
        });
        assert!(ruins.is_empty(), "artigo antes de nome:\n{}", ruins.join("\n"));
    }

    /// 3) Plurais: {{Nome|plural}} só com plural oficial (pt_plural e en_plural) em "nomes";
    /// e nenhum nome do jogo aparece no plural "solto" (ex.: "Small Soul Cores").
    #[test]
    fn plurais_dos_nomes() {
        let b = build();
        let nomes = b["nomes"].as_object().unwrap();
        for (k, v) in nomes {
            assert_eq!(v["pt_plural"].is_string(), v["en_plural"].is_string(), "{k}: plural só num idioma");
        }
        let mut ruins = Vec::new();
        textos(&b, "", &mut |_, v| {
            for s in [texto_pt(v), v["en"].as_str().unwrap_or("")] {
                for m in marcas(s) {
                    if let Some(nome) = m.strip_suffix("|plural") {
                        if !nomes.get(nome).is_some_and(|n| n["pt_plural"].is_string()) {
                            ruins.push(format!("{nome}: {{{{…|plural}}}} sem plural oficial"));
                        }
                    }
                }
                let sem_marcas: String = s.split("{{").map(|p| p.split_once("}}").map_or(p, |x| x.1)).collect();
                for k in nomes.keys().filter(|k| k.contains(' ')) {
                    if sem_marcas.contains(&format!("{k}s ")) || sem_marcas.contains(&format!("{k}s;")) || sem_marcas.ends_with(&format!("{k}s")) {
                        ruins.push(format!("plural solto de {k}: {s}"));
                    }
                }
            }
        });
        assert!(ruins.is_empty(), "{}", ruins.join("\n"));
        // sem plural oficial no poe2db: singular com a quantidade
        assert!(b.to_string().contains("{{Medium Soul Core}} x2"));
    }

    /// Nomes do jogo na build: todo {{Nome}} tem par pt/en em "nomes".
    #[test]
    fn nomes_da_build_tem_os_dois_idiomas() {
        let b: Value = serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap();
        let nomes = b["nomes"].as_object().expect("build sem \"nomes\"");
        assert!(nomes.len() > 150, "{}", nomes.len());
        for (k, v) in nomes {
            assert_eq!(v["en"].as_str(), Some(k.as_str()), "{k}: en diferente da chave");
            assert!(v["pt"].as_str().is_some_and(|s| !s.is_empty()), "{k} sem pt");
        }
        fn varrer(v: &Value, nomes: &serde_json::Map<String, Value>, n: &mut usize) {
            match v {
                Value::String(s) => {
                    for parte in s.split("{{").skip(1) {
                        let nome = parte.split("}}").next().unwrap().trim_end_matches("|plural");
                        *n += 1;
                        assert!(nomes.contains_key(nome), "{{{{{nome}}}}} sem entrada em \"nomes\"");
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| varrer(x, nomes, n)),
                Value::Object(o) => o.values().for_each(|x| varrer(x, nomes, n)),
                _ => {}
            }
        }
        let mut n = 0;
        varrer(&b, nomes, &mut n);
        assert!(n > 200, "{n}");
        // exemplos do pedido
        assert_eq!(nomes["Vastiri Outskirts"]["pt"], "Arredores de Vastiri");
        assert_eq!(nomes["Mawdun Mine"]["pt"], "Mina Mawdun");
        // o que não tem nome oficial em português está listado em "faltando"
        assert!(b.to_string().contains("Nomes sem tradução oficial em português"));
    }
}
