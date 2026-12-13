//! Lê o Client.txt do PoE 2 só pelo fim (tail), a cada 1,5 s.
//! Nunca lê o arquivo inteiro: na partida olha só os últimos 64 KB.
//! Eventos: entrada em área, subida de nível, morte e fala de NPC (inglês e português).

use serde_json::{json, Value};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const INTERVALO: Duration = Duration::from_millis(1500);
const JANELA_INICIAL: u64 = 64 * 1024;
const MAX_LEITURA: u64 = 1024 * 1024;

pub struct Handle {
    parar: Arc<AtomicBool>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

#[derive(Debug, PartialEq)]
pub enum Evento {
    Area(Value),
    Nivel { nome: String, classe: String, nivel: u32 },
    Morte { nome: String },
    /// Fala de NPC: "] Leitis: <<set:M>><<set:S>>Nos ajude!" (o marcador de voz <<set:…>> só existe em falas)
    Fala { npc: String, texto: String },
}

/// "[INFO Client 1] Leitis: <<set:M>><<set:MS>>Nos ajude!" -> ("Leitis", "Nos ajude!").
/// Chat ($jogador, #canal, @sussurro, &guilda) não tem o marcador e fica de fora.
fn fala(l: &str) -> Option<(String, String)> {
    let i = l.find("<<set:")?;
    let antes = l[..i].trim_end().strip_suffix(':')?;
    let j = antes.rfind("] ")?;
    let npc = antes[j + 2..].trim();
    if npc.is_empty() || npc.starts_with(['$', '#', '@', '&', '%', '*']) || npc.len() > 60 {
        return None;
    }
    let mut texto = String::new();
    let mut resto = &l[i..];
    while let Some(a) = resto.find("<<") {
        texto.push_str(&resto[..a]);
        match resto[a..].find(">>") {
            Some(b) => resto = &resto[a + b + 2..],
            None => { resto = ""; break; }
        }
    }
    texto.push_str(resto);
    Some((npc.to_string(), texto.trim().to_string()))
}

#[derive(Default)]
struct Parser {
    nivel: Option<u32>,
    codigo: Option<String>,
    ultima: Option<String>,
    novo_nivel: bool,
}

/// Mensagem do sistema ("] : texto"); chat começa com #, @, $, % etc. e não entra aqui.
fn mensagem(l: &str) -> Option<&str> {
    l.find("] : ").map(|i| l[i + 4..].trim_end())
}

impl Parser {
    fn linha(&mut self, l: &str) -> Option<Evento> {
        if let Some(i) = l.find("Generating level ") {
            // Generating level 15 area "G1_town" with seed 1
            let resto = &l[i + 17..];
            let nivel = resto.split_whitespace().next().and_then(|n| n.parse().ok());
            let codigo = resto.split('"').nth(1).map(|s| s.to_string());
            if nivel.is_some() {
                self.nivel = nivel;
                self.codigo = codigo;
                self.novo_nivel = true;
            }
            return None;
        }
        if let Some((npc, texto)) = fala(l) {
            return Some(Evento::Fala { npc, texto });
        }
        if let Some(m) = mensagem(l) {
            // "Nome (Classe) is now level 14" / "Nome (Classe) chegou ao nível 14"
            for chave in [") is now level ", ") chegou ao nível "] {
                if let Some(i) = m.find(chave) {
                    let (antes, n) = (&m[..i], &m[i + chave.len()..]);
                    if let (Some((nome, classe)), Ok(nivel)) = (antes.split_once(" ("), n.trim().parse::<u32>()) {
                        if !nome.contains(' ') {
                            return Some(Evento::Nivel { nome: nome.into(), classe: classe.into(), nivel });
                        }
                    }
                }
            }
            // "Nome has been slain." / "Nome morreu."
            for chave in [" has been slain.", " morreu."] {
                if let Some(nome) = m.strip_suffix(chave) {
                    if !nome.is_empty() && !nome.contains(' ') && !nome.contains(':') {
                        return Some(Evento::Morte { nome: nome.into() });
                    }
                }
            }
        }
        let area = if let Some(i) = l.find("You have entered ") {
            Some(&l[i + 17..])
        } else if let Some(i) = l.find("Você entrou em ") {
            Some(&l[i + "Você entrou em ".len()..])
        } else if let Some(i) = l.find("[SCENE] Set Source [") {
            Some(&l[i + 20..])
        } else {
            None
        }?;
        let area = area.trim_end().trim_end_matches(']').trim_end_matches('.').trim().to_string();
        if area.is_empty() || area.starts_with('(') || eh_titulo_de_ato(&area) {
            return None;
        }
        if self.ultima.as_deref() == Some(area.as_str()) && !self.novo_nivel {
            return None; // mesma área (ex.: SCENE + "You have entered")
        }
        self.novo_nivel = false;
        self.ultima = Some(area.clone());
        let ato = self.codigo.as_deref().and_then(ato_do_codigo);
        Some(Evento::Area(json!({
            "area": area,
            "nivel": self.nivel,
            "codigo": self.codigo,
            "ato": ato,
        })))
    }
}

/// "[SCENE] Set Source [Ato 1]" é o letreiro do ato, não uma área.
fn eh_titulo_de_ato(a: &str) -> bool {
    let mut p = a.split_whitespace();
    matches!(p.next(), Some("Ato") | Some("Act")) && p.next().map_or(false, |n| n.chars().all(|c| c.is_ascii_digit())) && p.next().is_none()
}

/// "G2_5" -> 2 ; "G1_town" -> 1
fn ato_do_codigo(c: &str) -> Option<u32> {
    let r = c.strip_prefix('G')?;
    let n: String = r.chars().take_while(|c| c.is_ascii_digit()).collect();
    if r[n.len()..].starts_with('_') {
        n.parse().ok()
    } else {
        None
    }
}

/// Lê o trecho [de, ate) e devolve o texto até a última quebra de linha completa.
fn ler_trecho(f: &mut File, de: u64, ate: u64) -> std::io::Result<(String, u64)> {
    f.seek(SeekFrom::Start(de))?;
    let mut buf = Vec::with_capacity((ate - de) as usize);
    f.take(ate - de).read_to_end(&mut buf)?;
    let fim = match buf.iter().rposition(|&b| b == b'\n') {
        Some(p) => p + 1,
        None => 0,
    };
    buf.truncate(fim);
    Ok((String::from_utf8_lossy(&buf).into_owned(), de + fim as u64))
}

/// `ao_evento(evento, inicial)`: inicial = veio da leitura dos últimos 64 KB na partida.
/// Situação do acompanhamento (mostrada no ⚙).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub ok: bool,
    pub msg: String,
    /// data de modificação do arquivo (ms desde 1970)
    pub modificado: u64,
    pub ultima_linha: String,
    /// o arquivo não muda há mais de 2 min com o jogo aberto
    pub parado: bool,
}

const PARADO_APOS: Duration = Duration::from_secs(120);

/// Abre só para leitura deixando o jogo continuar escrevendo (e até apagar/trocar o arquivo).
fn abrir(caminho: &PathBuf) -> std::io::Result<File> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(0x1 | 0x2 | 0x4); // FILE_SHARE_READ | WRITE | DELETE
    }
    o.open(caminho)
}

fn ms(t: std::io::Result<std::time::SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

pub fn iniciar<F, S>(caminho: PathBuf, ao_evento: F, status: S, jogo_aberto: fn() -> bool) -> Handle
where
    F: Fn(Evento, bool) + Send + 'static,
    S: Fn(&Info) + Send + 'static,
{
    iniciar_com(caminho, ao_evento, status, jogo_aberto, INTERVALO, PARADO_APOS)
}

/// Igual a `iniciar`, com intervalos ajustáveis (os testes usam intervalos curtos).
pub fn iniciar_com<F, S>(caminho: PathBuf, ao_evento: F, status: S, jogo_aberto: fn() -> bool, intervalo: Duration, parado_apos: Duration) -> Handle
where
    F: Fn(Evento, bool) + Send + 'static,
    S: Fn(&Info) + Send + 'static,
{
    let parar = Arc::new(AtomicBool::new(false));
    let p2 = parar.clone();
    std::thread::Builder::new()
        .name("client-txt".into())
        .spawn(move || {
            let mut parser = Parser::default();
            let mut pos: Option<u64> = None;
            let mut criado: Option<u64> = None; // identidade do arquivo: se mudar, foi trocado
            let mut info = Info::default();
            let mut ultima_mudanca = std::time::Instant::now();
            let mut tam_anterior = 0u64;
            let mut enviado: Option<Info> = None;
            while !p2.load(Ordering::Relaxed) {
                let res = (|| -> std::io::Result<()> {
                    // reabre a cada volta: pega arquivo trocado/recriado; tamanho vem do próprio handle
                    let mut f = abrir(&caminho)?;
                    let meta = f.metadata()?;
                    let tam = meta.len();
                    info.modificado = ms(meta.modified());
                    let c = ms(meta.created());
                    if criado.is_some_and(|x| x != c) && pos.is_some() {
                        pos = Some(0); // arquivo novo no lugar do antigo: lê desde o começo
                    }
                    criado = Some(c);
                    if tam != tam_anterior {
                        ultima_mudanca = std::time::Instant::now();
                        tam_anterior = tam;
                    }
                    let inicio = match pos {
                        None => tam.saturating_sub(JANELA_INICIAL),
                        Some(p) if tam < p => 0, // arquivo foi truncado
                        Some(p) => p,
                    };
                    if tam > inicio {
                        let de = inicio.max(tam.saturating_sub(MAX_LEITURA));
                        let (txt, novo) = ler_trecho(&mut f, de, tam)?;
                        let primeira = pos.is_none();
                        let (mut ult_area, mut ult_nivel) = (None, None);
                        for l in txt.lines() {
                            if !l.trim().is_empty() {
                                info.ultima_linha = l.chars().take(300).collect();
                            }
                            if let Some(ev) = parser.linha(l) {
                                if !primeira {
                                    ao_evento(ev, false);
                                    continue;
                                }
                                // na partida: só o estado atual (última área e último nível)
                                match ev {
                                    Evento::Area(_) => ult_area = Some(ev),
                                    Evento::Nivel { .. } => ult_nivel = Some(ev),
                                    Evento::Morte { .. } | Evento::Fala { .. } => {} // histórico não marca nada
                                }
                            }
                        }
                        if let Some(e) = ult_nivel {
                            ao_evento(e, true);
                        }
                        if let Some(e) = ult_area {
                            ao_evento(e, true);
                        }
                        pos = Some(novo);
                    } else if pos.is_none() {
                        pos = Some(tam);
                    }
                    Ok(())
                })();
                match &res {
                    Ok(_) => {
                        info.ok = true;
                        info.parado = ultima_mudanca.elapsed() > parado_apos && jogo_aberto();
                        info.msg = if info.parado { "Este Client.txt não está sendo atualizado".into() } else { "Lendo o Client.txt".into() };
                    }
                    Err(e) => {
                        info.ok = false;
                        info.parado = false;
                        info.msg = format!("Não consegui ler o Client.txt: {e}");
                    }
                }
                if enviado.as_ref() != Some(&info) {
                    status(&info);
                    enviado = Some(info.clone());
                }
                std::thread::sleep(intervalo);
            }
        })
        .expect("thread do log");
    Handle { parar }
}

/// Um personagem visto nas linhas de nível do log.
#[derive(Clone, Debug, PartialEq)]
pub struct Personagem {
    pub nome: String,
    pub classe: String,
    pub nivel: u32,
    /// ordem da última subida no log (maior = mais recente)
    pub ordem: u64,
}

/// Lê (uma vez, ao abrir) as linhas de nível dos últimos `max` bytes e devolve cada personagem
/// com a classe e o último nível. Só olha as linhas de nível; o resto do log é ignorado.
pub fn personagens(caminho: &PathBuf, max: u64) -> Vec<Personagem> {
    let Ok(mut f) = abrir(caminho) else { return vec![] };
    let Ok(tam) = f.metadata().map(|m| m.len()) else { return vec![] };
    let Ok((txt, _)) = ler_trecho(&mut f, tam.saturating_sub(max), tam) else { return vec![] };
    personagens_do_texto(&txt)
}

pub fn personagens_do_texto(txt: &str) -> Vec<Personagem> {
    let mut p = Parser::default();
    let mut out: Vec<Personagem> = Vec::new();
    for (i, l) in txt.lines().enumerate() {
        if !(l.contains(") chegou ao nível ") || l.contains(") is now level ")) {
            continue;
        }
        if let Some(Evento::Nivel { nome, classe, nivel }) = p.linha(l) {
            let ordem = i as u64 + 1;
            match out.iter_mut().find(|x| x.nome == nome) {
                Some(x) => *x = Personagem { nome, classe, nivel, ordem },
                None => out.push(Personagem { nome, classe, nivel, ordem }),
            }
        }
    }
    out
}

/// Quem acompanhar: o escolhido no ⚙ (se existir no log) ou, no automático, o que subiu de
/// nível por último entre os da classe da build (ex.: Shadow/Sombra). Sem ninguém da classe,
/// fica o mais recente de todos. Nunca mistura personagens.
pub fn ativo(lista: &[Personagem], escolhido: Option<&str>, classes: &[String]) -> Option<String> {
    if let Some(e) = escolhido.filter(|e| !e.is_empty()) {
        return Some(e.to_string()); // escolha manual vale mesmo antes de ele aparecer no log
    }
    let da_classe = |p: &&Personagem| {
        let c = crate::codigos::norm(&p.classe);
        classes.iter().any(|x| crate::codigos::norm(x) == c)
    };
    lista.iter().filter(da_classe).max_by_key(|p| p.ordem)
        .or_else(|| lista.iter().max_by_key(|p| p.ordem))
        .map(|p| p.nome.clone())
}

#[cfg(test)]
pub mod testes_publicos {
    /// Evento de uma linha solta (para testes de outros módulos).
    pub fn evento_de(l: &str) -> Option<super::Evento> {
        super::Parser::default().linha(l)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    // ---------------------------------------------------------------- personagens
    /// Log falso com dois personagens: um guerreiro nível 57 (antigo) e o Shadow nível 14/15 (recente).
    const DOIS: &str = "\
2026/10/01 10:00:00 1 a [INFO Client 1] : VelhoGuerreiro (Guerreiro) chegou ao nível 56
2026/10/01 10:30:00 1 a [INFO Client 1] : VelhoGuerreiro (Guerreiro) chegou ao nível 57
2026/10/01 10:31:00 1 a [INFO Client 1] [SCENE] Set Source [As Muralhas da Mansão]
2026/12/12 19:03:12 13941578 3ef23181 [INFO Client 21000] : piroteknico (Sombra) chegou ao nível 14
2026/12/12 21:31:48 22857109 775ae813 [INFO Client 21000] [SCENE] Set Source [Freythorn]
2026/12/12 21:35:00 23049515 3ef23181 [INFO Client 21000] : piroteknico (Sombra) chegou ao nível 15
";

    fn classes() -> Vec<String> {
        vec!["Shadow".into(), "Sombra".into(), "Infiltrator".into()]
    }

    #[test]
    fn lista_personagens_com_classe_e_ultimo_nivel() {
        let l = personagens_do_texto(DOIS);
        assert_eq!(l.len(), 2);
        let v = l.iter().find(|p| p.nome == "VelhoGuerreiro").unwrap();
        assert_eq!((v.classe.as_str(), v.nivel), ("Guerreiro", 57));
        let s = l.iter().find(|p| p.nome == "piroteknico").unwrap();
        assert_eq!((s.classe.as_str(), s.nivel), ("Sombra", 15)); // linha real do nível 15
    }

    #[test]
    fn automatico_pega_o_shadow_e_nunca_o_outro() {
        let mut l = personagens_do_texto(DOIS);
        assert_eq!(ativo(&l, None, &classes()).as_deref(), Some("piroteknico"));
        // mesmo se o guerreiro subir de nível depois, o automático continua no Shadow
        l.iter_mut().find(|p| p.nome == "VelhoGuerreiro").unwrap().ordem = 999;
        assert_eq!(ativo(&l, None, &classes()).as_deref(), Some("piroteknico"));
        // escolha manual no ⚙ vale
        assert_eq!(ativo(&l, Some("VelhoGuerreiro"), &classes()).as_deref(), Some("VelhoGuerreiro"));
        assert_eq!(ativo(&l, Some(""), &classes()).as_deref(), Some("piroteknico"));
        // sem ninguém da classe: o mais recente
        assert_eq!(ativo(&l, None, &["Bruxa".to_string()]).as_deref(), Some("VelhoGuerreiro"));
        assert_eq!(ativo(&[], None, &classes()), None);
    }

    // ---------------------------------------------------------------- tail com o arquivo sendo escrito
    use std::io::Write;
    use std::sync::mpsc;

    fn pasta() -> PathBuf {
        let d = std::env::temp_dir().join(format!("poe2build-teste-{}-{}", std::process::id(), agora_ns()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn agora_ns() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    }
    fn espera_area(rx: &mpsc::Receiver<(Evento, bool)>, nome: &str) {
        let fim = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < fim {
            if let Ok((Evento::Area(v), _)) = rx.recv_timeout(Duration::from_millis(200)) {
                if v["area"] == nome {
                    return;
                }
            }
        }
        panic!("área {nome} não chegou");
    }
    fn linha_area(cod: &str, nome: &str) -> String {
        format!("2026/12/12 21:00:00 1 a [DEBUG Client 1] Generating level 11 area \"{cod}\" with seed 1\n2026/12/12 21:00:00 1 a [INFO Client 1] [SCENE] Set Source [{nome}]\n")
    }

    #[test]
    fn acompanha_arquivo_aberto_pelo_jogo_truncado_e_trocado() {
        let d = pasta();
        let arq = d.join("Client.txt");
        // o "jogo" mantém o arquivo aberto e vai escrevendo
        let mut jogo = std::fs::OpenOptions::new().create(true).append(true).open(&arq).unwrap();
        jogo.write_all(DOIS.as_bytes()).unwrap();
        jogo.flush().unwrap();
        let (tx, rx) = mpsc::channel();
        let _h = iniciar_com(arq.clone(), move |ev, ini| { let _ = tx.send((ev, ini)); }, |_| {}, || false,
            Duration::from_millis(40), Duration::from_secs(60));
        espera_area(&rx, "Freythorn"); // estado inicial
        // escreve meia linha, depois o resto: não pode perder nem duplicar
        let l = linha_area("G1_13_1", "Glebas de Ogham");
        let (a, b) = l.split_at(30);
        jogo.write_all(a.as_bytes()).unwrap();
        jogo.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
        jogo.write_all(b.as_bytes()).unwrap();
        jogo.flush().unwrap();
        espera_area(&rx, "Glebas de Ogham");
        // nível do Shadow com o arquivo ainda aberto
        jogo.write_all("2026/12/12 21:40:00 1 a [INFO Client 1] : piroteknico (Sombra) chegou ao nível 16\n".as_bytes()).unwrap();
        jogo.flush().unwrap();
        let fim = std::time::Instant::now() + Duration::from_secs(5);
        let mut viu16 = false;
        while !viu16 && std::time::Instant::now() < fim {
            if let Ok((Evento::Nivel { nome, nivel, .. }, ini)) = rx.recv_timeout(Duration::from_millis(200)) {
                viu16 = nome == "piroteknico" && nivel == 16 && !ini;
            }
        }
        assert!(viu16, "nível 16 não chegou");
        // truncado (o jogo recomeça o log)
        drop(jogo);
        std::fs::write(&arq, linha_area("G1_14", "As Muralhas da Mansão")).unwrap();
        espera_area(&rx, "As Muralhas da Mansão");
        // trocado por outro arquivo (renomeado por cima)
        let novo = d.join("novo.txt");
        std::fs::write(&novo, linha_area("G1_12", "Freythorn")).unwrap();
        std::fs::rename(&novo, &arq).unwrap();
        espera_area(&rx, "Freythorn");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn avisa_quando_o_arquivo_para_com_o_jogo_aberto() {
        let d = pasta();
        let arq = d.join("Client.txt");
        std::fs::write(&arq, DOIS).unwrap();
        let (tx, rx) = mpsc::channel::<Info>();
        let _h = iniciar_com(arq.clone(), |_, _| {}, move |i| { let _ = tx.send(i.clone()); }, || true,
            Duration::from_millis(40), Duration::from_millis(300));
        let primeiro = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(primeiro.ok && !primeiro.parado);
        assert!(primeiro.ultima_linha.contains("chegou ao nível 15"), "{}", primeiro.ultima_linha);
        assert!(primeiro.modificado > 0);
        let parado = (0..50).find_map(|_| rx.recv_timeout(Duration::from_millis(200)).ok().filter(|i| i.parado));
        assert!(parado.is_some(), "não avisou que parou");
        // voltou a escrever: aviso some
        std::fs::OpenOptions::new().append(true).open(&arq).unwrap().write_all(linha_area("G1_4", "Grelwood").as_bytes()).unwrap();
        let voltou = (0..50).find_map(|_| rx.recv_timeout(Duration::from_millis(200)).ok().filter(|i| !i.parado));
        assert!(voltou.is_some());
        drop(_h);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn area(e: Option<Evento>) -> Value {
        match e {
            Some(Evento::Area(v)) => v,
            o => panic!("esperava área, veio {o:?}"),
        }
    }

    #[test]
    fn detecta_area_e_nivel() {
        let mut p = Parser::default();
        assert!(p.linha(r#"2026/12/12 20:00:00 1 abc [DEBUG Client 1] Generating level 14 area "G1_14" with seed 99"#).is_none());
        let ev = area(p.linha("2026/12/12 20:00:01 1 abc [INFO Client 1] : You have entered The Manor Ramparts."));
        assert_eq!(ev["area"], "The Manor Ramparts");
        assert_eq!(ev["nivel"], 14);
        assert_eq!(ev["ato"], 1);
        assert!(p.linha("[SCENE] Set Source [The Manor Ramparts]").is_none());
        assert!(p.linha("[SCENE] Set Source [(null)]").is_none());
        let ev = area(p.linha("... : Você entrou em Vila de Ogham."));
        assert_eq!(ev["area"], "Vila de Ogham");
    }

    #[test]
    fn linhas_reais_em_portugues() {
        // copiadas do Client.txt do jogo em PT-BR
        let mut p = Parser::default();
        assert!(p.linha(r#"2026/12/12 21:10:00 1 a [DEBUG Client 21000] Generating level 14 area "G1_14" with seed 2169924243"#).is_none());
        assert!(p.linha("2026/12/12 21:10:01 1 a [INFO Client 21000] [SCENE] Set Source [Ato 1]").is_none());
        let ev = area(p.linha("2026/12/12 21:10:02 1 a [INFO Client 21000] [SCENE] Set Source [As Muralhas da Mansão]"));
        assert_eq!((ev["area"].as_str(), ev["codigo"].as_str(), ev["ato"].as_u64()), (Some("As Muralhas da Mansão"), Some("G1_14"), Some(1)));
        assert_eq!(
            p.linha("2026/12/12 21:12:00 1 a [INFO Client 21000] : piroteknico (Sombra) chegou ao nível 14"),
            Some(Evento::Nivel { nome: "piroteknico".into(), classe: "Sombra".into(), nivel: 14 })
        );
        assert_eq!(
            p.linha("2026/12/12 21:13:00 1 a [INFO Client 20812] : piroteknico morreu."),
            Some(Evento::Morte { nome: "piroteknico".into() })
        );
        // chat não conta
        assert!(p.linha("2026/12/12 21:14:00 1 a [INFO Client 17280] #abyssbeach: o boss da mecanica morreu e não dropou nada").is_none());
        assert!(p.linha("2026/12/12 21:14:00 1 a [INFO Client 17280] @From fulano: piroteknico morreu.").is_none());
    }

    #[test]
    fn linhas_em_ingles() {
        let mut p = Parser::default();
        assert_eq!(
            p.linha("2026/12/12 20:00:00 1 a [INFO Client 1] : Hero (Shadow) is now level 15"),
            Some(Evento::Nivel { nome: "Hero".into(), classe: "Shadow".into(), nivel: 15 })
        );
        assert_eq!(p.linha("2026/12/12 20:00:00 1 a [INFO Client 1] : Hero has been slain."), Some(Evento::Morte { nome: "Hero".into() }));
    }

    #[test]
    fn codigo_para_ato() {
        assert_eq!(ato_do_codigo("G1_town"), Some(1));
        assert_eq!(ato_do_codigo("G12_3"), Some(12));
        assert_eq!(ato_do_codigo("Hideout"), None);
    }
}
