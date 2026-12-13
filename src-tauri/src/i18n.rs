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
                        let nome = parte.split("}}").next().unwrap();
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
