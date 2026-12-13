//! Leitura do texto de item do PoE 2 (Ctrl+C no jogo, inglês ou português) e nota pela build.
//! Código puro (sem Windows), coberto por testes no fim do arquivo.

use crate::i18n::trf;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Serialize, Default)]
pub struct Item {
    pub classe: String,
    pub espaco: String,           // anel, amuleto, cinto, luvas, botas, elmo, corpo, mao2, arma
    pub arma: Option<String>,     // adaga, bordao, arco… (só armas)
    pub raridade: String,
    pub nome: String,
    pub base: String,
    pub nivel_item: u32,
    pub nivel_req: u32,
    pub req: [u32; 3], // força, destreza, inteligência
    pub stats: BTreeMap<String, f64>,
    pub mods: Vec<String>,
}

// ------------------------------------------------------------------ texto

pub(crate) fn sem_acento(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// "Adds 3 to 7 Physical Damage" -> ("adds # to # physical damage", [3, 7])
fn molde(linha: &str) -> (String, Vec<f64>) {
    let l = sem_acento(&linha.trim().to_lowercase());
    let cs: Vec<char> = l.chars().collect();
    let (mut t, mut nums, mut i) = (String::new(), Vec::new(), 0);
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let mut n = String::new();
            while i < cs.len()
                && (cs[i].is_ascii_digit()
                    || ((cs[i] == '.' || cs[i] == ',') && i + 1 < cs.len() && cs[i + 1].is_ascii_digit() && !n.is_empty()))
            {
                n.push(if cs[i] == ',' { '.' } else { cs[i] });
                i += 1;
            }
            nums.push(n.parse().unwrap_or(0.0));
            t.push('#');
        } else {
            t.push(cs[i]);
            i += 1;
        }
    }
    (t.split_whitespace().collect::<Vec<_>>().join(" "), nums)
}

/// Tira sufixos como "(implicit)", "(augmented)", "(runa)".
fn limpa(l: &str) -> &str {
    let l = l.trim();
    if l.ends_with(')') {
        if let Some(i) = l.rfind(" (") {
            let dentro = &l[i + 2..l.len() - 1];
            if !dentro.is_empty() && dentro.chars().all(|c| c.is_alphabetic() || c == ' ') {
                return l[..i].trim_end();
            }
        }
    }
    l
}

fn sem_parenteses(s: &str) -> String {
    let (mut out, mut nivel) = (String::new(), 0);
    for c in s.chars() {
        match c {
            '(' => nivel += 1,
            ')' => nivel -= 1,
            c if nivel == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn espaco_da_classe(classe: &str) -> Option<(&'static str, Option<&'static str>)> {
    let c = sem_acento(&classe.to_lowercase());
    let tem = |xs: &[&str]| xs.iter().any(|x| c.contains(x));
    if tem(&["charm", "patua", "carga", "flask", "frasco", "jewel", "joia", "gem", "gema", "currency", "moeda", "rune", "runa", "map", "mapa"]) {
        return None;
    }
    let armas: [(&[&str], &str); 14] = [
        (&["dagger", "adaga"], "adaga"),
        (&["claw", "garra"], "garra"),
        (&["sword", "espada"], "espada"),
        (&["axe", "machado"], "machado"),
        (&["mace", "maca"], "maca"),
        (&["sceptre", "cetro"], "cetro"),
        (&["spear", "lanca"], "lanca"),
        (&["flail", "mangua"], "mangual"),
        (&["quarterstaff", "quarterstaves", "bordao", "bordoes"], "bordao"),
        (&["staff", "staves", "cajado"], "cajado"),
        (&["wand", "varinha"], "varinha"),
        (&["crossbow", "besta"], "besta"),
        (&["bow", "arco"], "arco"),
        (&["talisman", "talisma"], "talisma"),
    ];
    for (chaves, nome) in armas {
        if tem(chaves) {
            return Some(("arma", Some(nome)));
        }
    }
    let lado = [
        (&["ring", "anel", "aneis"][..], "anel"),
        (&["amulet", "amuleto"][..], "amuleto"),
        (&["belt", "cinto"][..], "cinto"),
        (&["glove", "luva"][..], "luvas"),
        (&["boot", "bota"][..], "botas"),
        (&["helmet", "elmo", "capacete"][..], "elmo"),
        (&["shield", "escudo", "buckler", "broquel", "broqueis", "foci", "focus", "foco", "quiver", "aljava"][..], "mao2"),
        (&["body armour", "armadura", "peitora"][..], "corpo"),
    ];
    lado.iter().find(|(k, _)| tem(k)).map(|(_, e)| (*e, None))
}

/// Parece texto de item do PoE 2? (verificação barata antes de analisar)
pub fn parece_item(t: &str) -> bool {
    let ini: String = t.chars().take(120).collect::<String>().to_lowercase();
    t.contains("--------")
        && (ini.starts_with("item class:") || ini.starts_with("classe do item:") || ini.contains("rarity:") || ini.contains("raridade:"))
}

pub fn ler(texto: &str) -> Option<Item> {
    if !parece_item(texto) {
        return None;
    }
    let texto = texto.replace("\r\n", "\n");
    let secoes: Vec<Vec<&str>> = texto
        .split("--------")
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
        .collect();
    let mut it = Item::default();
    let cab = secoes.first()?;
    let mut nomes = Vec::new();
    for l in cab {
        let ll = sem_acento(&l.to_lowercase());
        if let Some(v) = l.split_once(':').filter(|_| ll.starts_with("item class") || ll.starts_with("classe do item")) {
            it.classe = v.1.trim().to_string();
        } else if let Some(v) = l.split_once(':').filter(|_| ll.starts_with("rarity") || ll.starts_with("raridade")) {
            let r = sem_acento(&v.1.trim().to_lowercase());
            it.raridade = match r.as_str() {
                "magic" | "magico" => "magico",
                "rare" | "raro" => "raro",
                "unique" | "unico" => "unico",
                _ => "normal",
            }
            .into();
        } else {
            nomes.push(l.to_string());
        }
    }
    match nomes.len() {
        0 => {}
        1 => {
            it.nome = nomes[0].clone();
            it.base = nomes[0].clone();
        }
        _ => {
            it.nome = nomes[0].clone();
            it.base = nomes[1].clone();
        }
    }
    if it.classe.is_empty() {
        it.classe = it.base.clone();
    }
    let (espaco, arma) = espaco_da_classe(&it.classe).or_else(|| espaco_da_classe(&it.base))?;
    it.espaco = espaco.into();
    it.arma = arma.map(String::from);

    let (mut fis_med, mut aps, mut arm_prop, mut eva_prop, mut es_prop) = (None, None, None, None, None);
    let mut s: BTreeMap<String, f64> = BTreeMap::new();
    let mut add = |k: &str, v: f64| *s.entry(k.to_string()).or_insert(0.0) += v;
    let mut em_requisitos = false;

    for sec in secoes.iter().skip(1) {
        for l0 in sec {
            if l0.starts_with('{') || l0.starts_with('(') {
                continue; // descrições do Ctrl+Alt+C e textos de ajuda
            }
            let l = limpa(l0);
            let (t, n) = molde(l);
            // requisitos: "Requires: Level 14, 23 Dex" / "Requer: Nível 14, 23 Des"
            if t.starts_with("requires:") || t.starts_with("requer:") || t.starts_with("requirements:") || t.starts_with("requisitos:") {
                em_requisitos = true;
                let resto = l.split_once(':').map(|x| x.1).unwrap_or("");
                for parte in resto.split(',') {
                    let (pt, pn) = molde(&sem_parenteses(parte));
                    let v = pn.first().copied().unwrap_or(0.0) as u32;
                    match pt.as_str() {
                        "level #" | "nivel #" => it.nivel_req = v,
                        "# str" | "# for" => it.req[0] = v,
                        "# dex" | "# des" => it.req[1] = v,
                        "# int" => it.req[2] = v,
                        _ => {}
                    }
                }
                continue;
            }
            if em_requisitos {
                let v = n.first().copied().unwrap_or(0.0) as u32;
                match t.as_str() {
                    "level: #" | "nivel: #" => { it.nivel_req = v; continue; }
                    "str: #" | "for: #" | "strength: #" | "forca: #" => { it.req[0] = v; continue; }
                    "dex: #" | "des: #" | "dexterity: #" | "destreza: #" => { it.req[1] = v; continue; }
                    "int: #" | "intelligence: #" | "inteligencia: #" => { it.req[2] = v; continue; }
                    _ => em_requisitos = false,
                }
            }
            let x = |i: usize| n.get(i).copied().unwrap_or(0.0);
            match t.as_str() {
                "item level: #" | "nivel do item: #" => it.nivel_item = x(0) as u32,
                "physical damage: #-#" | "dano fisico: #-#" => fis_med = Some((x(0) + x(1)) / 2.0),
                "attacks per second: #" | "ataques por segundo: #" => aps = Some(x(0)),
                "armour: #" | "armadura: #" => arm_prop = Some(x(0)),
                "evasion rating: #" | "evasao: #" => eva_prop = Some(x(0)),
                "energy shield: #" | "escudo de energia: #" => es_prop = Some(x(0)),
                // dano físico
                "adds # to # physical damage to attacks" | "adds # to # physical damage"
                | "adiciona de # a # de dano fisico aos ataques" | "adiciona de # a # de dano fisico" => add("fis_plano", (x(0) + x(1)) / 2.0),
                "#% increased physical damage" | "dano fisico aumentado em #%" => add("fis_pct", x(0)),
                "+# to level of all melee skills" | "+# ao nivel de todas as habilidades corpo a corpo" => add("nivel_melee", x(0)),
                // movimento
                "#% increased movement speed" | "velocidade de movimento aumentada em #%" => add("vel_mov", x(0)),
                "#% reduced movement speed" | "velocidade de movimento reduzida em #%" => add("vel_mov", -x(0)),
                // vida e defesas
                "+# to maximum life" | "+# de vida maxima" => add("vida", x(0)),
                "+# to armour" | "+# de armadura" => add("arm_plana", x(0)),
                "+# to evasion rating" | "+# de evasao" => add("eva_plana", x(0)),
                // raridade
                "#% increased rarity of items found" | "raridade de itens encontrados aumentada em #%" => add("raridade", x(0)),
                "#% reduced rarity of items found" | "raridade de itens encontrados reduzida em #%" => add("raridade", -x(0)),
                _ => {
                    if !res(&t, x(0), &mut add) && !atributos(&t, x(0), &mut add) {
                        // afixos da tabela (espírito, +nível de projétil…); os locais de defesa já
                        // estão na propriedade do item. O que a nota não usa fica só na lista.
                        if let Some(a) = afixo(&t).filter(|a| !a.local) {
                            let v = if t.starts_with("adds # to #") || t.starts_with("adiciona de # a #") { (x(0) + x(1)) / 2.0 } else { x(0) };
                            for k in a.chaves {
                                add(k, v);
                            }
                        }
                    }
                }
            }
            if !t.contains(':') {
                it.mods.push(l.to_string());
            }
        }
    }
    if let (Some(f), Some(a)) = (fis_med, aps) {
        s.insert("dps_fisico".into(), (f * a * 10.0).round() / 10.0);
    }
    if let Some(a) = arm_prop.or(s.remove("arm_plana")) {
        s.insert("armadura".into(), a);
    }
    if let Some(e) = eva_prop.or(s.remove("eva_plana")) {
        s.insert("evasao".into(), e);
    }
    if let Some(e) = es_prop.or(s.remove("es")) {
        s.insert("es".into(), e);
    }
    s.remove("arm_plana");
    s.remove("eva_plana");
    it.stats = s;
    Some(it)
}

// ------------------------------------------------------------------ afixos (tabela PT/EN)

/// Um afixo conhecido: texto em inglês e em português (do poe2db), com `#` no lugar dos números.
/// `chaves`: stats da nota que ele mexe. `local`: só vale no próprio item (defesa %), então não
/// soma na leitura (a propriedade do item já inclui), mas conta como "o guia quer isto aqui".
pub struct Afixo {
    pub en: &'static str,
    pub pt: Option<&'static str>,
    pub chaves: &'static [&'static str],
    pub local: bool,
}

const fn af(en: &'static str, pt: &'static str, chaves: &'static [&'static str]) -> Afixo {
    Afixo { en, pt: Some(pt), chaves, local: false }
}
const fn af_local(en: &'static str, pt: &'static str, chaves: &'static [&'static str]) -> Afixo {
    Afixo { en, pt: Some(pt), chaves, local: true }
}

/// Textos em português conferidos nas páginas de itens do poe2db (pt). Sem tradução: `pt: None`.
pub static AFIXOS: &[Afixo] = &[
    af("Adds # to # Physical Damage to Attacks", "Adiciona de # a # de dano físico aos ataques", &["fis_plano"]),
    af("Adds # to # Physical Damage", "Adiciona de # a # de dano físico", &["fis_plano"]),
    af("Adds # to # Cold damage to Attacks", "Adiciona de # a # de dano de frio aos ataques", &["frio_plano"]),
    af("Adds # to # Lightning damage to Attacks", "Adiciona de # a # de dano elétrico aos ataques", &["raio_plano"]),
    af("#% increased Physical Damage", "Dano físico aumentado em #%", &["fis_pct"]),
    af("+# to Level of all Melee Skills", "+# ao nível de todas as habilidades corpo a corpo", &["nivel_melee"]),
    af("+# to Level of all Projectile Skills", "+# ao nível de todas as habilidades de projétil", &["nivel_proj"]),
    af("+# to Level of all Spell Skills", "+# ao nível de todas as habilidades de magia", &["nivel_magia"]),
    af("+# to Spirit", "+# de espírito", &["espirito"]),
    af("#% increased Attack Speed", "Velocidade de ataque aumentada em #%", &["vel_ataque"]),
    af("#% increased Cast Speed", "Velocidade de conjuração aumentada em #%", &["vel_conj"]),
    af("#% increased Movement Speed", "Velocidade de movimento aumentada em #%", &["vel_mov"]),
    af("+# to maximum Life", "+# de vida máxima", &["vida"]),
    af("+# to maximum Mana", "+# de mana máximo", &["mana"]),
    af("+# to maximum Energy Shield", "+# de escudo de energia máximo", &["es"]),
    af("#% increased maximum Energy Shield", "Escudo de energia máximo aumentado em #%", &["es_pct"]),
    af_local("#% increased Energy Shield", "Escudo de energia aumentado em #%", &["es"]),
    af_local("#% increased Evasion and Energy Shield", "Evasão e escudo de energia aumentados em #%", &["evasao", "es"]),
    af_local("#% increased Armour", "Armadura aumentada em #%", &["armadura"]),
    af("+# to Armour", "+# de armadura", &["armadura"]),
    af("+# to Evasion Rating", "+# de evasão", &["evasao"]),
    af("Leech #% of Physical Attack Damage as Life", "#% do dano de ataques físicos é roubado como vida", &["roubo_vida"]),
    Afixo { en: "Leeches #% of Physical Damage as Life", pt: None, chaves: &["roubo_vida"], local: false },
    af("#% increased amount of Mana Leeched", "Quantidade de mana roubado aumentada em #%", &["roubo_mana"]),
    af("#% increased Rarity of Items found", "Raridade de itens encontrados aumentada em #%", &["raridade"]),
    af("#% increased Critical Hit Chance", "Chance de golpe crítico aumentada em #%", &["critico"]),
    af("#% increased Critical Hit Chance for Spells", "Chance de golpe crítico de magias aumentada em #%", &["critico"]),
    af("#% increased Spell Damage", "Dano mágico aumentado em #%", &["dano_magia"]),
    af("#% increased Cold Damage", "Dano de frio aumentado em #%", &["dano_frio"]),
    af("#% increased Lightning Damage", "Dano elétrico aumentado em #%", &["dano_raio"]),
    af("Gain #% of Damage as Extra Cold Damage", "Ganha #% do dano como dano de frio adicional", &["dano_frio"]),
    af("#% increased Mana Regeneration Rate", "Velocidade de regeneração de mana aumentada em #%", &["regen_mana"]),
    af("#% increased Energy Shield Recharge Rate", "Velocidade de recarga do escudo de energia aumentada em #%", &["recarga_es"]),
    af("+#% to Fire Resistance", "+#% à resistência a dano de fogo", &["res_fogo"]),
    af("+#% to Cold Resistance", "+#% à resistência a dano de frio", &["res_frio"]),
    af("+#% to Lightning Resistance", "+#% à resistência a dano elétrico", &["res_raio"]),
    af("+#% to Chaos Resistance", "+#% à resistência a dano de caos", &["res_caos"]),
    af("+#% to all Elemental Resistances", "+#% a todas as resistências elementais", &["res_fogo", "res_frio", "res_raio"]),
    af("+# to Strength", "+# à Força", &["forca"]),
    af("+# to Dexterity", "+# à Destreza", &["destreza"]),
    af("+# to Intelligence", "+# à Inteligência", &["inteligencia"]),
    af("+# to all Attributes", "+# a todos os atributos", &["forca", "destreza", "inteligencia"]),
];

/// Procura o afixo pelo molde (inglês ou português, sem acento e em minúsculas).
pub fn afixo(t: &str) -> Option<&'static Afixo> {
    AFIXOS.iter().find(|a| molde(a.en).0 == t || a.pt.is_some_and(|p| molde(p).0 == t))
}

/// Linha de afixo do guia -> (afixo conhecido, números).
pub fn afixo_da_linha(linha: &str) -> Option<(&'static Afixo, Vec<f64>)> {
    let (t, n) = molde(limpa(linha));
    afixo(&t).map(|a| (a, n))
}

fn num_txt(v: f64, en: bool) -> String {
    let s = if (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) } else { format!("{}", v) };
    if en { s } else { s.replace('.', ",") }
}

/// Texto do afixo em português (None se não há tradução conferida).
pub fn afixo_pt(linha: &str) -> Option<String> {
    let (a, n) = afixo_da_linha(linha)?;
    let mut nums = n.into_iter();
    Some(a.pt?.split('#').enumerate().map(|(i, p)| if i == 0 { p.to_string() } else { format!("{}{}", nums.next().map(|v| num_txt(v, false)).unwrap_or_default(), p) }).collect())
}

fn res(t: &str, v: f64, add: &mut impl FnMut(&str, f64)) -> bool {
    let (sinal, corpo) = match t.chars().next() {
        Some('+') => (1.0, &t[1..]),
        Some('-') => (-1.0, &t[1..]),
        _ => return false,
    };
    let alvos: &[&str] = match corpo {
        "#% to fire resistance" | "#% a resistencia a dano de fogo" => &["res_fogo"],
        "#% to cold resistance" | "#% a resistencia a dano de frio" => &["res_frio"],
        "#% to lightning resistance" | "#% a resistencia a dano eletrico" => &["res_raio"],
        "#% to chaos resistance" | "#% a resistencia a dano de caos" => &["res_caos"],
        "#% to fire and cold resistances" | "#% a resistencia a dano de fogo e frio" => &["res_fogo", "res_frio"],
        "#% to fire and lightning resistances" | "#% a resistencia a dano de fogo e eletrico" => &["res_fogo", "res_raio"],
        "#% to cold and lightning resistances" | "#% a resistencia a dano de frio e eletrico" => &["res_frio", "res_raio"],
        "#% to all elemental resistances" | "#% a todas as resistencias elementais" => &["res_fogo", "res_frio", "res_raio"],
        _ => return false,
    };
    for a in alvos {
        add(a, sinal * v);
    }
    true
}

fn atributos(t: &str, v: f64, add: &mut impl FnMut(&str, f64)) -> bool {
    let alvos: &[&str] = match t {
        "+# to strength" | "+# a forca" | "+# de forca" => &["forca"],
        "+# to dexterity" | "+# a destreza" | "+# de destreza" => &["destreza"],
        "+# to intelligence" | "+# a inteligencia" | "+# de inteligencia" => &["inteligencia"],
        "+# to strength and dexterity" | "+# a forca e a destreza" => &["forca", "destreza"],
        "+# to strength and intelligence" | "+# a forca e a inteligencia" => &["forca", "inteligencia"],
        "+# to dexterity and intelligence" | "+# a destreza e a inteligencia" => &["destreza", "inteligencia"],
        "+# to all attributes" | "+# a todos os atributos" => &["forca", "destreza", "inteligencia"],
        _ => return false,
    };
    for a in alvos {
        add(a, v);
    }
    true
}

// ------------------------------------------------------------------ nota

#[derive(Debug, Clone)]
pub struct StatPeso {
    pub chave: String,
    pub rotulo: String,
    pub peso: String,
    pub unidade: f64,
    pub espacos: Option<Vec<String>>,
    pub teto: Option<f64>,
    pub apos_nivel: Option<(u32, String)>,
}

#[derive(Debug, Clone, Default)]
pub struct Pesos {
    pub niveis: HashMap<String, f64>,
    pub armas: Vec<String>,
    pub stats: Vec<StatPeso>,
}

impl Pesos {
    pub fn de_json(v: &Value) -> Pesos {
        let mut p = Pesos::default();
        if let Some(o) = v["niveis"].as_object() {
            for (k, n) in o {
                p.niveis.insert(k.clone(), n.as_f64().unwrap_or(0.0));
            }
        }
        if p.niveis.is_empty() {
            for (k, n) in [("muito_alto", 4.0), ("alto", 3.0), ("medio", 2.0), ("baixo", 1.0), ("zero", 0.0)] {
                p.niveis.insert(k.into(), n);
            }
        }
        p.armas = v["armas_principais"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if let Some(o) = v["stats"].as_object() {
            for (k, s) in o {
                p.stats.push(StatPeso {
                    chave: k.clone(),
                    rotulo: s["rotulo"].as_str().unwrap_or(k).to_string(),
                    peso: s["peso"].as_str().unwrap_or("medio").to_string(),
                    unidade: s["unidade"].as_f64().filter(|u| *u > 0.0).unwrap_or(1.0),
                    espacos: s["espacos"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
                    teto: s["teto"].as_f64(),
                    apos_nivel: s["apos_nivel"]["nivel"]
                        .as_u64()
                        .map(|n| (n as u32, s["apos_nivel"]["peso"].as_str().unwrap_or("baixo").to_string())),
                });
            }
        }
        p
    }

    pub fn peso_de(&self, s: &StatPeso, nivel: u32) -> f64 {
        self.peso(s, nivel)
    }

    fn peso(&self, s: &StatPeso, nivel: u32) -> f64 {
        let nome = match &s.apos_nivel {
            Some((n, p)) if nivel >= *n => p,
            _ => &s.peso,
        };
        self.niveis.get(nome).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Contexto {
    pub nivel: u32,                    // 0 = desconhecido
    pub atributos: Option<[u32; 3]>,   // None = não verificar
    pub extra: HashMap<String, f64>,   // resistência vinda de árvore/charms (ajuste manual)
    pub limite_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Resultado {
    pub simbolo: String, // ↑ ↓ = ✕
    pub cor: String,     // verde, vermelho, cinza, laranja
    pub titulo: String,
    pub linhas: Vec<String>,
    pub pct: f64,
    pub espaco: String, // espaço comparado (anel1, botas…)
}

pub const ESPACOS: [&str; 10] = ["arma", "mao2", "elmo", "corpo", "luvas", "botas", "cinto", "amuleto", "anel1", "anel2"];

pub fn nome_espaco(e: &str) -> String {
    crate::i18n::tr_ou(&format!("espaco.{e}"), "?")
}

/// Rótulo do stat no idioma do app (o da build é a reserva).
pub fn rotulo(s: &StatPeso) -> String {
    crate::i18n::tr_ou(&format!("stat.{}", s.chave), &s.rotulo)
}

fn vale(s: &StatPeso, espaco: &str) -> bool {
    s.espacos.as_ref().map_or(true, |e| e.iter().any(|x| x == espaco))
}

/// Soma de um stat nos itens equipados, menos o espaço indicado, mais o ajuste manual.
fn outros(eq: &HashMap<String, Item>, sem: &str, chave: &str, ctx: &Contexto) -> f64 {
    eq.iter()
        .filter(|(k, _)| k.as_str() != sem)
        .map(|(_, i)| i.stats.get(chave).copied().unwrap_or(0.0))
        .sum::<f64>()
        + ctx.extra.get(chave).copied().unwrap_or(0.0)
}

/// Contribuição de cada stat do item para a nota, já considerando o teto de resistência.
fn contribuicoes(it: Option<&Item>, eq: &HashMap<String, Item>, sem: &str, p: &Pesos, ctx: &Contexto) -> Vec<(f64, f64)> {
    p.stats
        .iter()
        .map(|s| {
            let Some(it) = it else { return (0.0, 0.0) };
            if !vale(s, &it.espaco) {
                return (0.0, 0.0);
            }
            let v = it.stats.get(&s.chave).copied().unwrap_or(0.0);
            let ef = match s.teto {
                Some(t) => {
                    let o = outros(eq, sem, &s.chave, ctx);
                    (o + v).min(t) - o.min(t)
                }
                None => v,
            };
            (v, p.peso(s, ctx.nivel) * ef / s.unidade)
        })
        .collect()
}

pub fn nota(it: &Item, eq: &HashMap<String, Item>, sem: &str, p: &Pesos, ctx: &Contexto) -> f64 {
    contribuicoes(Some(it), eq, sem, p, ctx).iter().map(|c| c.1).sum()
}

fn num(v: f64) -> String {
    let a = v.abs();
    let s = if (a - a.round()).abs() < 0.05 { format!("{}", a.round() as i64) } else if crate::i18n::en() { format!("{:.1}", a) } else { format!("{:.1}", a).replace('.', ",") };
    format!("{}{}", if v < 0.0 { "−" } else { "+" }, s)
}

/// Em que espaço o item entraria (anéis: o vazio ou o pior dos dois).
pub fn espaco_alvo(novo: &Item, eq: &HashMap<String, Item>, p: &Pesos, ctx: &Contexto) -> String {
    if novo.espaco != "anel" {
        return novo.espaco.clone();
    }
    for e in ["anel1", "anel2"] {
        if !eq.contains_key(e) {
            return e.into();
        }
    }
    let n1 = nota(&eq["anel1"], eq, "anel1", p, ctx);
    let n2 = nota(&eq["anel2"], eq, "anel2", p, ctx);
    if n2 < n1 { "anel2".into() } else { "anel1".into() }
}

pub fn avaliar(novo: &Item, eq: &HashMap<String, Item>, p: &Pesos, ctx: &Contexto) -> Resultado {
    let alvo = espaco_alvo(novo, eq, p, ctx);
    let velho = eq.get(&alvo);
    let cn = contribuicoes(Some(novo), eq, &alvo, p, ctx);
    let cv = contribuicoes(velho, eq, &alvo, p, ctx);
    let (nn, nv): (f64, f64) = (cn.iter().map(|c| c.1).sum(), cv.iter().map(|c| c.1).sum());
    let pct = if nv > 0.01 { (nn - nv) / nv * 100.0 } else if nn > 0.01 { 100.0 } else { 0.0 };

    // impedimentos
    let mut faltas = Vec::new();
    if let Some(tipo) = &novo.arma {
        if !p.armas.is_empty() && !p.armas.iter().any(|a| a == tipo) {
            let armas: Vec<String> = p.armas.iter().map(|a| crate::i18n::tr_ou(&format!("arma.{a}"), a)).collect();
            faltas.push(trf("seta.nao_serve", &[("armas", &armas.join("/"))]));
        }
    }
    if ctx.nivel > 0 && novo.nivel_req > ctx.nivel {
        let f = novo.nivel_req - ctx.nivel;
        faltas.push(trf(if f > 1 { "seta.faltam_niveis" } else { "seta.falta_nivel" }, &[("n", &f), ("req", &novo.nivel_req)]));
    }
    if let Some(a) = ctx.atributos {
        for (i, nome) in ["attr.for", "attr.des", "attr.int"].iter().enumerate() {
            if novo.req[i] > a[i] {
                faltas.push(trf("seta.falta_attr", &[("n", &(novo.req[i] - a[i])), ("attr", &crate::i18n::tr(nome)), ("req", &novo.req[i])]));
            }
        }
    }

    // o que muda, ordenado pelo peso na nota
    let mut mudancas: Vec<(f64, String)> = Vec::new();
    for (i, s) in p.stats.iter().enumerate() {
        let (vn, wn) = cn[i];
        let (vv, wv) = cv[i];
        let d = vn - vv;
        if d.abs() < 0.05 || !vale(s, &novo.espaco) {
            continue;
        }
        let pct_txt = if s.chave.starts_with("res_") || s.chave == "vel_mov" || s.chave == "raridade" { "%" } else { "" };
        let mut t = format!("{}{} {}", num(d), pct_txt, rotulo(s));
        if s.teto.is_some() {
            let total = outros(eq, &alvo, &s.chave, ctx) + vn;
            t.push_str(&trf("seta.fica", &[("v", &(total.round() as i64))]));
        }
        mudancas.push(((wn - wv).abs() + d.abs() * 1e-6, t));
    }
    mudancas.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut linhas: Vec<String> = faltas.clone();
    linhas.extend(mudancas.into_iter().map(|m| m.1));
    linhas.truncate(3);

    let nome_alvo = nome_espaco(&alvo);
    let (simbolo, cor) = if !faltas.is_empty() {
        ("✕", "laranja")
    } else if pct > ctx.limite_pct {
        ("↑", "verde")
    } else if pct < -ctx.limite_pct {
        ("↓", "vermelho")
    } else {
        ("=", "cinza")
    };
    let titulo = match velho {
        None => trf("seta.vazio", &[("espaco", &nome_alvo)]),
        Some(_) if pct.abs() < 0.5 => trf("seta.igual", &[("espaco", &nome_alvo)]),
        Some(_) => trf("seta.vs", &[("d", &format!("{}{}", if pct > 0.0 { "+" } else { "−" }, pct.abs().round() as i64)), ("espaco", &nome_alvo)]),
    };
    Resultado { simbolo: simbolo.into(), cor: cor.into(), titulo, linhas, pct, espaco: alvo }
}

// ------------------------------------------------------------------ testes

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    const ANEL_EN: &str = "Item Class: Rings
Rarity: Rare
Storm Loop
Ruby Ring
--------
Requires: Level 24
--------
Item Level: 31
--------
+21% to Fire Resistance (implicit)
--------
Adds 3 to 7 Physical Damage to Attacks
+17% to Cold Resistance
+42 to maximum Life
12% increased Rarity of Items found
";

    const ANEL_PT: &str = "Classe do Item: Anéis
Raridade: Raro
Laço Sombrio
Anel de Ferro
--------
Requer: Nível 18
--------
Nível do Item: 22
--------
Adiciona de 1 a 4 de dano físico aos ataques (implicit)
--------
+15% à resistência a dano de fogo
+28 de vida máxima
+12 à Força
";

    const ADAGA_EN: &str = "Item Class: Daggers
Rarity: Rare
Gloom Fang
Glass Shank
--------
Physical Damage: 12-45 (augmented)
Critical Hit Chance: 6.00%
Attacks per Second: 1.50
--------
Requires: Level 16, 30 (unmet) Dex, 30 Int
--------
Item Level: 20
--------
Adds 4 to 11 Physical Damage
62% increased Physical Damage
+1 to Level of all Melee Skills
+11% to Lightning Resistance
";

    const ADAGA_PT: &str = "Classe do Item: Adagas
Raridade: Mágico
Adaga Simples Cruel
--------
Dano Físico: 8-30 (augmented)
Chance de golpe crítico: 6,00%
Ataques por Segundo: 1,45
--------
Requer: Nível 8, 12 Des, 12 Int
--------
Nível do Item: 10
--------
Dano físico aumentado em 45%
";

    const BOTAS_EN: &str = "Item Class: Boots
Rarity: Rare
Dusk Track
Laced Boots
--------
Evasion Rating: 96 (augmented)
--------
Requires: Level 22, 33 Dex
--------
Item Level: 25
--------
25% increased Movement Speed
+31 to maximum Life
+24% to Fire Resistance
+9% to Chaos Resistance
";

    const BOTAS_PT: &str = "Classe do Item: Botas
Raridade: Raro
Passos do Vazio
Botas de Couro
--------
Evasão: 60
--------
Requer: Nível 11, 18 Des
--------
Nível do Item: 14
--------
Velocidade de movimento aumentada em 15%
+20% à resistência a dano de frio
";

    const LUVAS_EN: &str = "Item Class: Gloves
Rarity: Rare
Grim Grip
Suede Bracers
--------
Evasion Rating: 41
--------
Requires: Level 12, 20 Dex
--------
Item Level: 15
--------
Adds 2 to 5 Physical Damage to Attacks
+14% to Fire and Cold Resistances
+19 to Strength
";

    const LUVAS_PT: &str = "Classe do Item: Luvas
Raridade: Mágico
Luvas de Camurça do Gigante
--------
Evasão: 35
--------
Requer: Nível 30, 40 Des
--------
Nível do Item: 33
--------
+20 à Força e à Destreza
";

    const CAJADO_EN: &str = "Item Class: Quarterstaves
Rarity: Rare
Doom Pillar
Wrapped Quarterstaff
--------
Physical Damage: 20-41
Attacks per Second: 1.40
--------
Requires: Level 15, 25 Str, 25 Dex
--------
Item Level: 18
--------
85% increased Physical Damage
";

    const CAJADO_PT: &str = "Classe do Item: Bordões
Raridade: Normal
Bordão Envolto
--------
Dano Físico: 9-18
Ataques por Segundo: 1,40
--------
Requer: Nível 1
--------
Nível do Item: 3
";

    fn pesos() -> Pesos {
        let b: Value = serde_json::from_str(include_str!("../../builds/shadow-adagas.json")).unwrap();
        Pesos::de_json(&b["pesosItens"])
    }
    fn ctx(nivel: u32) -> Contexto {
        Contexto { nivel, atributos: None, extra: HashMap::new(), limite_pct: 10.0 }
    }

    #[test]
    fn le_anel_ingles() {
        let i = ler(ANEL_EN).unwrap();
        assert_eq!((i.espaco.as_str(), i.raridade.as_str(), i.nome.as_str(), i.base.as_str()), ("anel", "raro", "Storm Loop", "Ruby Ring"));
        assert_eq!((i.nivel_req, i.nivel_item), (24, 31));
        assert_eq!(i.stats["fis_plano"], 5.0);
        assert_eq!(i.stats["res_fogo"], 21.0);
        assert_eq!(i.stats["res_frio"], 17.0);
        assert_eq!(i.stats["vida"], 42.0);
        assert_eq!(i.stats["raridade"], 12.0);
    }

    #[test]
    fn le_anel_portugues() {
        let i = ler(ANEL_PT).unwrap();
        assert_eq!((i.espaco.as_str(), i.raridade.as_str(), i.nivel_req), ("anel", "raro", 18));
        assert_eq!(i.stats["fis_plano"], 2.5);
        assert_eq!(i.stats["res_fogo"], 15.0);
        assert_eq!(i.stats["vida"], 28.0);
        assert_eq!(i.stats["forca"], 12.0);
    }

    #[test]
    fn le_adagas() {
        let i = ler(ADAGA_EN).unwrap();
        assert_eq!((i.espaco.as_str(), i.arma.as_deref()), ("arma", Some("adaga")));
        assert_eq!(i.req, [0, 30, 30]);
        assert_eq!(i.stats["dps_fisico"], 42.8); // (12+45)/2 × 1.5
        assert_eq!(i.stats["nivel_melee"], 1.0);
        assert_eq!(i.stats["res_raio"], 11.0);
        let p = ler(ADAGA_PT).unwrap();
        assert_eq!((p.raridade.as_str(), p.nome.as_str()), ("magico", "Adaga Simples Cruel"));
        assert!((p.stats["dps_fisico"] - 27.55).abs() < 0.06); // 19 × 1,45 (vírgula decimal)
        assert_eq!(p.stats["fis_pct"], 45.0);
        assert_eq!(p.req, [0, 12, 12]);
    }

    #[test]
    fn le_botas_e_luvas() {
        let b = ler(BOTAS_EN).unwrap();
        assert_eq!(b.espaco, "botas");
        assert_eq!((b.stats["vel_mov"], b.stats["evasao"], b.stats["res_caos"]), (25.0, 96.0, 9.0));
        let bp = ler(BOTAS_PT).unwrap();
        assert_eq!((bp.stats["vel_mov"], bp.stats["evasao"], bp.stats["res_frio"]), (15.0, 60.0, 20.0));
        let l = ler(LUVAS_EN).unwrap();
        assert_eq!((l.espaco.as_str(), l.stats["fis_plano"], l.stats["res_fogo"], l.stats["res_frio"], l.stats["forca"]), ("luvas", 3.5, 14.0, 14.0, 19.0));
        let lp = ler(LUVAS_PT).unwrap();
        assert_eq!((lp.stats["forca"], lp.stats["destreza"], lp.req[1]), (20.0, 20.0, 40));
    }

    #[test]
    fn cajado_nao_serve() {
        let p = pesos();
        for t in [CAJADO_EN, CAJADO_PT] {
            let c = ler(t).unwrap();
            assert_eq!(c.arma.as_deref(), Some("bordao"));
            let r = avaliar(&c, &HashMap::new(), &p, &ctx(20));
            assert_eq!(r.simbolo, "✕");
            assert!(r.linhas[0].contains("Não serve"), "{:?}", r.linhas);
        }
    }

    /// A seta sai no idioma do app; a leitura do item continua aceitando PT e EN.
    #[test]
    fn seta_em_portugues_e_ingles() {
        let p = pesos();
        let mut eq = HashMap::new();
        eq.insert("botas".to_string(), ler(BOTAS_EN).unwrap());
        for modo in ["pt", "misto", "misto_trad", "en"] {
            crate::i18n::definir(modo);
            let r = avaliar(&ler(BOTAS_PT).unwrap(), &eq, &p, &ctx(30));
            let c = avaliar(&ler(CAJADO_EN).unwrap(), &HashMap::new(), &p, &ctx(20));
            let v = avaliar(&ler(ANEL_EN).unwrap(), &HashMap::new(), &p, &ctx(30));
            if modo == "en" {
                assert!(r.titulo.ends_with("% vs Boots"), "{}", r.titulo);
                assert!(r.linhas.iter().any(|l| l.contains("fire res. (total 0%)")), "{:?}", r.linhas);
                assert!(c.linhas[0].starts_with("Not usable: the build uses dagger"), "{:?}", c.linhas);
                assert_eq!(v.titulo, "Ring 1: nothing equipped");
            } else {
                assert!(r.titulo.ends_with("% vs Botas"), "{}", r.titulo);
                assert!(r.linhas.iter().any(|l| l.contains("res. fogo (fica 0%)")), "{:?}", r.linhas);
                assert!(c.linhas[0].starts_with("Não serve: a build usa adaga"), "{:?}", c.linhas);
                assert_eq!(v.titulo, "Anel 1: nada equipado");
            }
        }
        crate::i18n::definir("misto");
    }

    #[test]
    fn ignora_texto_que_nao_e_item() {
        assert!(ler("minha senha 123").is_none());
        assert!(ler("Item Class: Stackable Currency\nRarity: Currency\nOrb of Transmutation\n--------\nStack Size: 3/40\n").is_none());
    }

    #[test]
    fn compara_com_pior_anel_e_teto_de_resistencia() {
        let p = pesos();
        let mut eq = HashMap::new();
        eq.insert("anel1".to_string(), ler(ANEL_EN).unwrap());
        eq.insert("anel2".to_string(), ler(ANEL_PT).unwrap());
        // o anel PT é o pior: o novo é comparado com ele
        let r = avaliar(&ler(ANEL_EN).unwrap(), &eq, &p, &ctx(30));
        assert_eq!(r.espaco, "anel2");
        assert_eq!(r.simbolo, "↑", "{r:?}");
        // botas com +24% fogo: com 75% de fogo já em outros itens, o excesso vale 0
        let mut c = ctx(30);
        c.extra.insert("res_fogo".into(), 75.0);
        let sem_teto = nota(&ler(BOTAS_EN).unwrap(), &HashMap::new(), "botas", &p, &ctx(30));
        let com_teto = nota(&ler(BOTAS_EN).unwrap(), &HashMap::new(), "botas", &p, &c);
        assert!((sem_teto - com_teto - 3.0 * 24.0 / 10.0).abs() < 1e-9);
    }

    #[test]
    fn piora_mostra_res_que_cai() {
        let p = pesos();
        let mut eq = HashMap::new();
        eq.insert("botas".to_string(), ler(BOTAS_EN).unwrap());
        let r = avaliar(&ler(BOTAS_PT).unwrap(), &eq, &p, &ctx(30));
        assert_eq!(r.simbolo, "↓", "{r:?}");
        assert_eq!(r.linhas.len(), 3);
        assert_eq!(r.linhas[0], "−24% res. fogo (fica 0%)");
        assert_eq!(r.linhas[1], "+20% res. frio (fica 20%)");
    }

    #[test]
    fn falta_nivel_e_atributo() {
        let p = pesos();
        let mut c = ctx(10);
        c.atributos = Some([20, 15, 10]);
        let r = avaliar(&ler(ADAGA_EN).unwrap(), &HashMap::new(), &p, &c);
        assert_eq!(r.simbolo, "✕");
        assert_eq!(r.linhas[0], "Faltam 6 níveis (requer 16)");
        assert_eq!(r.linhas[1], "Faltam 15 Des (requer 30)");
        assert_eq!(r.linhas[2], "Faltam 20 Int (requer 30)");
    }

    #[test]
    fn parecido_da_igual_e_raridade_perde_peso() {
        let p = pesos();
        let mut eq = HashMap::new();
        eq.insert("luvas".to_string(), ler(LUVAS_EN).unwrap());
        let r = avaliar(&ler(LUVAS_EN).unwrap(), &eq, &p, &ctx(30));
        assert_eq!((r.simbolo.as_str(), r.titulo.as_str()), ("=", "igual a Luvas"));
        let a = ler(ANEL_EN).unwrap();
        assert!(nota(&a, &HashMap::new(), "anel1", &p, &ctx(45)) < nota(&a, &HashMap::new(), "anel1", &p, &ctx(30)));
        let _ = json!({});
    }
}
