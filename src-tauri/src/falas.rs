//! Falas de NPC no Client.txt marcam objetivos sozinhas ("✓ automático").
//!
//! Regra: quando um NPC da lista `npcs` da build fala, marca o PRIMEIRO objetivo pendente do
//! ato atual que cita esse NPC, se você estiver numa das áreas do objetivo ou na cidade do ato
//! (`cidade`). Objetivo sem áreas só conta na cidade. Uma marcação por NPC por visita à área
//! (quem chama controla isso), para o Varric falando seis vezes não marcar seis itens.
//! Objetivos desfeitos à mão (`auto_nao`) não são marcados de novo.

use crate::codigos::norm;
use serde_json::{json, Value};

/// Entrada da lista `npcs` que corresponde a quem falou no log, se valer neste ato.
fn npc_da_build<'a>(build: &'a Value, falante: &str, ato: u64) -> Option<Vec<String>> {
    let f = norm(falante);
    for e in build["npcs"].as_array()? {
        let nomes: Vec<String> = e["nomes"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).map(norm).collect();
        if !nomes.iter().any(|n| *n == f) {
            continue;
        }
        if let Some(atos) = e["atos"].as_array() {
            if !atos.iter().any(|a| a.as_u64() == Some(ato)) {
                return None;
            }
        }
        return Some(nomes);
    }
    None
}

fn cita(texto: &str, nomes: &[String]) -> bool {
    let t = format!(" {} ", norm(texto));
    nomes.iter().any(|n| t.contains(&format!(" {} ", n)))
}

/// Tenta marcar. `pb` é o progresso desta build ({"checks": {}, "auto": {}, "auto_nao": {}}).
/// `area` é o evento de área atual (com "ato", "area" e talvez "canonica").
/// Devolve a chave marcada ("ato1/agora/leitis").
pub fn marcar(build: &Value, pb: &mut Value, area: &Value, falante: &str, agora: u64) -> Option<String> {
    let n = area["ato"].as_u64()?;
    let ato = build["atos"].as_array()?.get(n as usize - 1)?;
    let nomes = npc_da_build(build, falante, n)?;
    let aqui: Vec<String> = [area["area"].as_str(), area["canonica"].as_str()].into_iter().flatten().map(norm).collect();
    if aqui.is_empty() {
        return None;
    }
    let na_cidade = ato["cidade"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).any(|c| aqui.contains(&norm(c)));
    let id_ato = ato["id"].as_str()?;
    for s in ato["secoes"].as_array()? {
        if s["tipo"] != "checklist" {
            continue;
        }
        for it in s["itens"].as_array().into_iter().flatten() {
            let k = format!("{}/{}/{}", id_ato, s["id"].as_str().unwrap_or(""), it["id"].as_str().unwrap_or(""));
            if pb["checks"][&k].as_bool() == Some(true) || pb["auto_nao"][&k].as_bool() == Some(true) {
                continue;
            }
            if it["auto"] == false || !cita(crate::i18n::texto_pt(&it["texto"]), &nomes) {
                continue;
            }
            let na_area = it["areas"].as_array().into_iter().flatten().filter_map(|a| a.as_str()).any(|a| aqui.contains(&norm(a)));
            if !(na_area || na_cidade) {
                continue;
            }
            if !pb.is_object() {
                *pb = json!({});
            }
            for campo in ["checks", "auto"] {
                if !pb[campo].is_object() {
                    pb[campo] = json!({});
                }
            }
            pb["checks"][&k] = json!(true);
            pb["auto"][&k] = json!({"npc": falante, "area": area["area"], "t": agora});
            return Some(k);
        }
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::logwatch::testes_publicos::evento_de;

    fn build() -> Value {
        serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap()
    }

    fn area(nome: &str, ato: u64) -> Value {
        json!({"area": nome, "ato": ato})
    }

    // linhas reais do Client.txt (cliente em português)
    const LEITIS: &str = "2026/12/12 18:50:39 13188140 3ef23181 [INFO Client 17280] Leitis: <<set:M>><<set:S>><<set:MS>>Nos ajude!";
    const RENLY: &str = "2026/12/11 23:09:07 25645296 3ef23181 [INFO Client 20812] Renly: <<set:M>><<set:S>><<set:MS>>Gostou de alguma coisa?";
    const VARRIC: &str = "2026/12/11 17:16:32 4490312 3ef23181 [INFO Client 25888] Varric: <<set:M>><<set:S>><<set:MS>>Que o Grande Lobo carregue todos vocês!";
    const UNA: &str = "2026/12/12 16:52:18 6087546 3ef23181 [INFO Client 17280] Una: <<set:M>><<set:S>><<set:MS>>As magias antigas ainda vivem! O caminho se abriu. Vá depressa, por favor.";
    const FINN: &str = "2026/12/12 18:19:01 11290000 3ef23181 [INFO Client 17280] Finn: <<set:M>><<set:S>><<set:MS>>Tá, isso é sinistro.";
    const CHAT: &str = "2026/12/12 18:00:00 1 a [INFO Client 17280] #abyssbeach: $fulano: Leitis: <<set:M>>oi";
    const JOGADOR: &str = "2026/12/12 18:00:00 1 a [INFO Client 17280] $Netharys: Leitis é chata";

    fn npc(l: &str) -> String {
        match evento_de(l) {
            Some(crate::logwatch::Evento::Fala { npc, .. }) => npc,
            o => panic!("esperava fala, veio {o:?}"),
        }
    }

    #[test]
    fn le_falas_reais_e_ignora_chat() {
        assert_eq!(npc(LEITIS), "Leitis");
        assert_eq!(npc(RENLY), "Renly");
        assert_eq!(npc(VARRIC), "Varric");
        match evento_de(UNA) {
            Some(crate::logwatch::Evento::Fala { texto, .. }) => assert!(texto.starts_with("As magias antigas")),
            o => panic!("{o:?}"),
        }
        assert!(!matches!(evento_de(CHAT), Some(crate::logwatch::Evento::Fala { .. })));
        assert!(!matches!(evento_de(JOGADOR), Some(crate::logwatch::Evento::Fala { .. })));
    }

    #[test]
    fn leitis_na_area_certa_marca_e_fora_dela_nao() {
        let b = build();
        let mut pb = json!({});
        // Leitis falou na Vila de Ogham (fora das áreas do objetivo e fora da cidade): nada
        assert_eq!(marcar(&b, &mut pb, &area("Vilarejo de Ogham", 1), &npc(LEITIS), 1), None);
        // nas Muralhas da Mansão: marca "Fale com a Leitis"
        assert_eq!(marcar(&b, &mut pb, &area("As Muralhas da Mansão", 1), &npc(LEITIS), 2).as_deref(), Some("ato1/agora/leitis"));
        assert_eq!(pb["auto"]["ato1/agora/leitis"]["npc"], "Leitis");
        // de novo: o próximo objetivo que cita a Leitis (a rota das Muralhas)
        assert_eq!(marcar(&b, &mut pb, &area("As Muralhas da Mansão", 1), &npc(LEITIS), 3).as_deref(), Some("ato1/rota/ramparts"));
        assert_eq!(marcar(&b, &mut pb, &area("As Muralhas da Mansão", 1), &npc(LEITIS), 4), None);
    }

    #[test]
    fn na_cidade_vale_para_objetivo_sem_area() {
        let b = build();
        let mut pb = json!({});
        let k = marcar(&b, &mut pb, &area("Acampamento Clearfell", 1), &npc(RENLY), 1).unwrap();
        assert!(k.starts_with("ato1/"), "{k}");
        // fora da cidade e fora das áreas: não
        let mut pb2 = json!({});
        assert_eq!(marcar(&b, &mut pb2, &area("Margem do Rio", 1), &npc(RENLY), 1), None);
    }

    #[test]
    fn varric_no_resgate_marca_o_objetivo_de_clearfell() {
        let b = build();
        let mut pb = json!({});
        // "Entregue os mantimentos (40/40)" tem "auto": false: marca a rota de Clearfell (resgate do Varek)
        let k = marcar(&b, &mut pb, &json!({"area": "Clearfell", "ato": 1, "canonica": "Clearfell"}), &npc(VARRIC), 1);
        assert_eq!(k.as_deref(), Some("ato1/rota/clearfell"));
    }

    #[test]
    fn desfeito_a_mao_nao_volta() {
        let b = build();
        let mut pb = json!({"auto_nao": {"ato1/agora/charm": true}});
        // Finn falou na cidade: o único objetivo do Finn foi desfeito, então nada
        assert_eq!(marcar(&b, &mut pb, &area("Acampamento Clearfell", 1), &npc(FINN), 1), None);
    }

    #[test]
    fn npc_que_e_chefe_em_outro_ato_nao_conta() {
        let b = build();
        let mut pb = json!({});
        // Asala só conta no Ato 2 (no 6 é chefe)
        assert_eq!(marcar(&b, &mut pb, &area("Sonho de Asala", 6), "Asala", 1), None);
        assert!(marcar(&b, &mut pb, &area("A Caravana Ardura", 2), "Asala", 1).is_some());
        // "O Encapuzado" (nome em português no log) = Hooded One
        let mut pb = json!({});
        assert_eq!(marcar(&b, &mut pb, &area("A Caravana Ardura", 2), "O Encapuzado", 1).as_deref(), Some("ato2/rota/ardura-caravan"));
    }

    #[test]
    fn sem_ato_ou_npc_fora_da_lista_nao_marca() {
        let b = build();
        let mut pb = json!({});
        assert_eq!(marcar(&b, &mut pb, &json!({"area": "Clearfell"}), "Varric", 1), None);
        assert_eq!(marcar(&b, &mut pb, &area("Margem do Rio", 1), "Homem Ferido", 1), None);
        assert_eq!(pb, json!({}));
    }
}
