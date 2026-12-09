//! Testes dos grupos `app`, `base`, `clones` e `textos` do `cba admin` (#496).
//!
//! O que não depende das restrições do sistema roda pelo `rodar_com`, como o
//! processo real. `base configurar` e `base trocar` recusam pastas temporárias
//! (as dos testes), então são chamadas pelas funções internas com as restrições
//! vazias, com a entrada lida como o processo lê.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use cba_core::dados::DiretorioDados;
use serde_json::Value;

use super::registro::{Acao, Entrada, ler_entrada};
use super::saida::{Codigo, Resultado, json_do_resultado};
use super::{GRUPOS, base, rodar_com, textos};
use crate::base::{VigiaBase, acompanhar_trocas, travar_troca};
use crate::primeiro_uso::{self, Restricoes};

struct Execucao {
    codigo: i32,
    saida: String,
    erros: String,
}

fn rodar_em(dados: &DiretorioDados, args: &[&str]) -> Execucao {
    let mut todos: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    todos.push("--json".into());
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let d = dados.clone();
    let codigo = rodar_com(GRUPOS, &todos, move || Ok(d), &mut o, &mut e);
    Execucao {
        codigo,
        saida: String::from_utf8(o).unwrap(),
        erros: String::from_utf8(e).unwrap(),
    }
}

fn json(e: &Execucao) -> Value {
    serde_json::from_str(&e.saida).unwrap_or_else(|err| panic!("{err}: {}{}", e.saida, e.erros))
}

fn ok(e: Execucao) -> Value {
    assert_eq!(e.codigo, 0, "{}{}", e.saida, e.erros);
    json(&e)["dados"].clone()
}

fn erro(e: &Execucao, codigo: Codigo) -> String {
    assert_eq!(e.codigo, codigo.saida(), "{}{}", e.saida, e.erros);
    let v = json(e);
    assert_eq!(v["erro"]["codigo"], codigo.nome(), "{v}");
    v["erro"]["mensagem"].as_str().unwrap().to_string()
}

fn acao(grupo: &str, nome: &str) -> &'static Acao {
    GRUPOS
        .iter()
        .find(|g| g.nome == grupo)
        .unwrap()
        .acoes
        .iter()
        .find(|a| a.nome == nome)
        .unwrap()
}

fn entrada(grupo: &str, nome: &str, args: &[&str]) -> Entrada {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    ler_entrada(acao(grupo, nome), &args, "teste").unwrap()
}

fn dados_de(r: Resultado) -> Value {
    json_do_resultado(&r)["dados"].clone()
}

/// `base configurar` sem as restrições do sistema.
fn configurar(dados: &DiretorioDados, args: &[&str]) -> Resultado {
    base::configurar_base(
        dados,
        &Restricoes::default(),
        &entrada("base", "configurar", args),
    )
}

/// `base trocar` sem as restrições do sistema.
fn trocar(dados: &DiretorioDados, args: &[&str]) -> Resultado {
    base::trocar_base(
        dados,
        &Restricoes::default(),
        &entrada("base", "trocar", args),
    )
}

struct Local {
    _dir: tempfile::TempDir,
    raiz: PathBuf,
    dados: DiretorioDados,
}

impl Local {
    fn caminho(&self, nome: &str) -> String {
        self.raiz.join(nome).to_str().unwrap().to_string()
    }
}

fn local() -> Local {
    let dir = tempfile::tempdir().unwrap();
    let raiz = dunce::canonicalize(dir.path()).unwrap();
    let dados = DiretorioDados::em(raiz.join("dados"));
    Local {
        _dir: dir,
        raiz,
        dados,
    }
}

fn com_base() -> Local {
    let l = local();
    configurar(&l.dados, &[&l.caminho("base")]).unwrap();
    l
}

/// Cadastra o projeto do sistema fictício (a base precisa estar escolhida).
fn cadastrar_fixture(dados: &DiretorioDados) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/faturamento-exemplo");
    primeiro_uso::cadastrar_projeto(
        dados,
        &primeiro_uso::PedidoProjeto {
            nome: "Faturamento Exemplo".into(),
            pastas: vec![dunce::canonicalize(fixture).unwrap().display().to_string()],
            ..Default::default()
        },
    )
    .unwrap();
}

/// Um termo novo no glossário do projeto cadastrado, na base.
fn escrever_termo(base: &Path, nome: &str) {
    let pasta = base.join("faturamento-exemplo").join("glossario");
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(
        pasta.join(format!("{nome}.md")),
        format!("---\ntipo: termo\ntermo: {nome}\n---\n\nTermo de teste.\n"),
    )
    .unwrap();
}

fn ids(pendencias: &Value) -> Vec<&str> {
    pendencias
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect()
}

#[test]
fn do_zero_ao_inicio_sem_abrir_telas() {
    let l = local();
    let s = ok(rodar_em(&l.dados, &["app", "situacao"]));
    assert_eq!(s["pronto"], false);
    assert_eq!(
        ids(&s["pendencias"]),
        ["cliente", "base", "primeiro_uso", "projeto"]
    );
    for p in s["pendencias"].as_array().unwrap() {
        assert!(
            p["orientacao"].as_str().unwrap().starts_with("cba admin "),
            "{p}"
        );
    }

    // Concluir antes da base: recusado, com a orientação.
    let m = erro(
        &rodar_em(&l.dados, &["app", "primeiro-uso", "concluir"]),
        Codigo::Validacao,
    );
    assert!(m.contains("base configurar"), "{m}");

    let c = ok(rodar_em(&l.dados, &["app", "cliente", "claude-code"]));
    assert_eq!(c["cliente"], "terminalEmbutido");
    let b = dados_de(configurar(&l.dados, &[&l.caminho("base")]));
    assert_eq!(b["configurada"], true);
    assert!(l.raiz.join("base").join("_templates").is_dir());
    let f = ok(rodar_em(&l.dados, &["app", "primeiro-uso", "concluir"]));
    assert_eq!(f["primeiroUsoConcluido"], true);

    // O app abre direto no Início (a tela decide por primeiroUsoConcluido) e
    // está pronto para cadastrar projetos.
    let s = primeiro_uso::situacao(&l.dados).unwrap();
    assert!(s.primeiro_uso_concluido);
    let s = ok(rodar_em(&l.dados, &["app", "situacao"]));
    assert_eq!(s["cliente"], "terminalEmbutido");
    assert_eq!(ids(&s["pendencias"]), ["projeto"]);
    assert_eq!(s["pronto"], false);
}

#[test]
fn situacao_pronta_sem_pendencias() {
    let l = com_base();
    ok(rodar_em(&l.dados, &["app", "cliente", "claude-desktop"]));
    cadastrar_fixture(&l.dados);
    ok(rodar_em(&l.dados, &["app", "primeiro-uso", "concluir"]));
    let s = ok(rodar_em(&l.dados, &["app", "situacao"]));
    assert_eq!(s["pronto"], true, "{s}");
    assert_eq!(s["pendencias"], Value::Array(vec![]));
    assert_eq!(s["cliente"], "claudeDesktop");
}

#[test]
fn erros_de_uso_do_app() {
    let l = local();
    let m = erro(
        &rodar_em(&l.dados, &["app", "cliente", "vscode"]),
        Codigo::Uso,
    );
    assert!(m.contains("claude-code ou claude-desktop"), "{m}");
    erro(&rodar_em(&l.dados, &["app", "cliente"]), Codigo::Uso);
    erro(
        &rodar_em(&l.dados, &["app", "primeiro-uso", "refazer"]),
        Codigo::Uso,
    );
    assert!(!l.dados.config().exists(), "nada foi gravado");
}

#[test]
fn base_configurar_simula_recusa_e_nao_troca_em_silencio() {
    let l = local();
    // --simular não cria nada.
    let s = dados_de(configurar(&l.dados, &[&l.caminho("base"), "--simular"]));
    assert_eq!(
        (s["estado"].as_str(), s["configurada"].as_bool()),
        (Some("nova"), Some(false))
    );
    assert!(s["recusa"].is_null());
    assert!(!l.raiz.join("base").exists());
    // Caminho relativo e pasta no diretório de dados do app: validação.
    let e = configurar(&l.dados, &["relativa/base"]).unwrap_err();
    assert_eq!(e.codigo, Codigo::Validacao);
    let dentro = l.dados.raiz().join("base");
    let e = configurar(&l.dados, &[dentro.to_str().unwrap()]).unwrap_err();
    assert_eq!(e.codigo, Codigo::Validacao);
    assert!(e.mensagem.contains("diretório de dados"), "{}", e.mensagem);
    let s = dados_de(configurar(
        &l.dados,
        &[dentro.to_str().unwrap(), "--simular"],
    ));
    assert!(s["recusa"].as_str().unwrap().contains("diretório de dados"));

    configurar(&l.dados, &[&l.caminho("base")]).unwrap();
    // De novo na mesma pasta: tudo bem (recria o que faltar).
    std::fs::remove_dir_all(l.raiz.join("base")).unwrap();
    configurar(&l.dados, &[&l.caminho("base")]).unwrap();
    assert!(l.raiz.join("base").is_dir());
    // Outra pasta: conflito, com a orientação de base trocar.
    let e = configurar(&l.dados, &[&l.caminho("outra")]).unwrap_err();
    assert_eq!(e.codigo, Codigo::Conflito);
    assert!(
        e.mensagem.contains("cba admin base trocar"),
        "{}",
        e.mensagem
    );
    assert!(!l.raiz.join("outra").exists());
}

#[test]
fn base_mostrar_e_reindexar() {
    let l = local();
    let m = erro(
        &rodar_em(&l.dados, &["base", "mostrar"]),
        Codigo::NaoEncontrado,
    );
    assert!(m.contains("base configurar"), "{m}");
    erro(
        &rodar_em(&l.dados, &["base", "reindexar"]),
        Codigo::NaoEncontrado,
    );

    configurar(&l.dados, &[&l.caminho("base")]).unwrap();
    cadastrar_fixture(&l.dados);
    escrever_termo(&l.raiz.join("base"), "fatura");
    let r = ok(rodar_em(&l.dados, &["base", "reindexar"]));
    assert!(r["indexados"].as_u64().unwrap() >= 1, "{r}");
    let b = ok(rodar_em(&l.dados, &["base", "mostrar"]));
    assert_eq!(b["caminho"], l.caminho("base"));
    assert_eq!(b["existe"], true);
    assert!(b["arquivos"].as_u64().unwrap() >= 1);
    assert!(b["bytes"].as_u64().unwrap() > 0);
    assert_eq!(b["git"], false);
    assert!(b["indiceAtualizadoEm"].as_u64().is_some(), "{b}");
}

#[test]
fn base_trocar_confirma_simula_e_recusa_como_a_tela() {
    let l = com_base();
    std::fs::write(l.raiz.join("base").join("nota.md"), "# Nota\n").unwrap();
    let nova = l.caminho("nova");

    // Sem --modo, ou com modo desconhecido: uso.
    let e = ler_entrada(acao("base", "trocar"), std::slice::from_ref(&nova), "p").unwrap_err();
    assert_eq!(e.codigo, Codigo::Uso);
    assert_eq!(
        trocar(&l.dados, &[&nova, "--modo", "copiar"])
            .unwrap_err()
            .codigo,
        Codigo::Uso
    );

    // Sem --confirmar: diz o que faria e não faz.
    let e = trocar(&l.dados, &[&nova, "--modo", "mover"]).unwrap_err();
    assert_eq!(e.codigo, Codigo::ConfirmacaoNecessaria);
    assert!(e.mensagem.contains("Moveria a base"), "{}", e.mensagem);
    assert!(e.mensagem.contains("--confirmar"), "{}", e.mensagem);
    assert!(!Path::new(&nova).exists());

    // --simular: a conferência, sem trocar.
    let s = dados_de(trocar(&l.dados, &[&nova, "--modo", "mover", "--simular"]));
    assert!(s["recusa"].is_null() && s["recusaMover"].is_null(), "{s}");
    assert_eq!(s["modo"], "mover");
    assert!(s["arquivos"].as_u64().unwrap() >= 1);

    // Pasta aninhada: recusada nos dois modos (validação), com a conferência.
    let dentro = l.raiz.join("base").join("sub");
    for modo in ["mover", "reapontar"] {
        let e = trocar(
            &l.dados,
            &[dentro.to_str().unwrap(), "--modo", modo, "--confirmar"],
        )
        .unwrap_err();
        assert_eq!(e.codigo, Codigo::Validacao, "{}", e.mensagem);
        assert!(
            e.mensagem.contains("dentro da base atual"),
            "{}",
            e.mensagem
        );
        assert!(e.detalhes.is_some());
    }
    let s = dados_de(trocar(
        &l.dados,
        &[dentro.to_str().unwrap(), "--modo", "mover", "--simular"],
    ));
    assert!(
        s["recusa"]
            .as_str()
            .unwrap()
            .contains("dentro da base atual")
    );

    // Sessão aberta: aviso, como a tela (não impede).
    cba_session::sessoes::Sessoes::do_diretorio(&l.dados)
        .alterar("sessao-aberta", |_| {
            Some(cba_session::sessoes::RegistroSessao::novo(
                "sessao-aberta",
                "faturamento",
                1,
            ))
        })
        .unwrap();
    let r = trocar(&l.dados, &[&nova, "--modo", "mover", "--simular"]).unwrap();
    assert!(
        r.avisos
            .iter()
            .any(|a| a.contains("1 conversa com o Claude")),
        "{:?}",
        r.avisos
    );
    let e = trocar(&l.dados, &[&nova, "--modo", "mover"]).unwrap_err();
    assert!(e.mensagem.contains("Feche as conversas"), "{}", e.mensagem);

    // Mover de verdade: copia, confere, apaga a origem e reconstrói o índice.
    let r = trocar(&l.dados, &[&nova, "--modo", "mover", "--confirmar"]).unwrap();
    assert!(r.avisos.iter().any(|a| a.contains("conversa")));
    let d = dados_de(Ok(r));
    assert_eq!(d["base"], nova);
    assert_eq!(d["origemApagada"], true);
    assert!(d["indexados"].as_u64().is_some());
    assert!(Path::new(&nova).join("nota.md").is_file());
    assert!(!l.raiz.join("base").exists());

    // Reapontar: os documentos ficam onde estão, com o aviso.
    let r = trocar(
        &l.dados,
        &[&l.caminho("outra"), "--modo", "reapontar", "--confirmar"],
    )
    .unwrap();
    assert!(
        r.avisos.iter().any(|a| a.contains("continuam lá")),
        "{:?}",
        r.avisos
    );
    assert!(Path::new(&nova).join("nota.md").is_file());
    assert_eq!(
        primeiro_uso::situacao(&l.dados).unwrap().base,
        Some(l.raiz.join("outra"))
    );
}

#[cfg(unix)]
#[test]
fn base_trocar_recusa_mover_com_link_simbolico() {
    let l = com_base();
    std::os::unix::fs::symlink(&l.raiz, l.raiz.join("base").join("atalho")).unwrap();
    let e = trocar(
        &l.dados,
        &[&l.caminho("nova"), "--modo", "mover", "--confirmar"],
    )
    .unwrap_err();
    assert_eq!(e.codigo, Codigo::Validacao);
    assert!(e.mensagem.contains("link simbólico"), "{}", e.mensagem);
    assert!(!l.raiz.join("nova").exists());
    // Reapontar continua possível.
    trocar(
        &l.dados,
        &[&l.caminho("nova"), "--modo", "reapontar", "--confirmar"],
    )
    .unwrap();
}

/// A vigia de um app aberto (outro processo, aqui outra instância da
/// `VigiaBase` assinando o diário do app): pausa durante a troca e religa na
/// base nova sozinha.
#[test]
fn base_trocar_pausa_e_religa_a_vigia_do_app_aberto() {
    let l = com_base();
    cadastrar_fixture(&l.dados);
    let vigia = std::sync::Arc::new(VigiaBase::default());
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    vigia.assinar(move |s| {
        let _ = tx.lock().unwrap().send(*s);
    });
    let vigias = crate::vigia::Vigias::em(l.dados.eventos(), crate::vigia::INTERVALO);
    acompanhar_trocas(&vigias, &vigia, l.dados.clone());
    vigia.garantir(&l.dados, Duration::from_millis(30));
    assert_eq!(vigia.base_vigiada(), Some(l.raiz.join("base")));
    let _ = rx.recv_timeout(Duration::from_millis(300));

    // Com a trava da troca, as rodadas param: uma edição não é indexada.
    let trava = travar_troca(&l.dados).unwrap();
    while rx.try_recv().is_ok() {}
    escrever_termo(&l.raiz.join("base"), "pausa");
    assert!(
        rx.recv_timeout(Duration::from_millis(300)).is_err(),
        "a vigia rodou durante a troca"
    );
    drop(trava);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("a vigia voltou depois da troca");

    // A troca pelo CLI: a vigia passa para a base nova.
    trocar(
        &l.dados,
        &[&l.caminho("nova"), "--modo", "reapontar", "--confirmar"],
    )
    .unwrap();
    let inicio = Instant::now();
    while vigia.base_vigiada() != Some(l.raiz.join("nova")) {
        assert!(
            inicio.elapsed() < Duration::from_secs(5),
            "a vigia não religou na base nova: {:?}",
            vigia.base_vigiada()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    vigia.parar();
}

#[test]
fn clones_pasta_mostra_e_grava() {
    let l = local();
    let s = ok(rodar_em(&l.dados, &["clones", "pasta"]));
    assert_eq!(s["escolhida"], false);
    assert_eq!(s["pasta"], s["sugerida"]);
    let m = erro(
        &rodar_em(&l.dados, &["clones", "pasta", "relativa"]),
        Codigo::Validacao,
    );
    assert!(m.contains("caminho completo"), "{m}");
    let pasta = l.caminho("repos");
    let s = ok(rodar_em(&l.dados, &["clones", "pasta", &pasta]));
    assert_eq!(
        (s["pasta"].as_str(), s["escolhida"].as_bool()),
        (Some(pasta.as_str()), Some(true))
    );
    let s = ok(rodar_em(&l.dados, &["clones", "pasta"]));
    assert_eq!(s["pasta"], pasta);
}

#[test]
fn textos_listar_exportar_e_restaurar() {
    let l = local();
    let m = erro(
        &rodar_em(&l.dados, &["textos", "listar"]),
        Codigo::Validacao,
    );
    assert!(m.contains("base configurar"), "{m}");

    configurar(&l.dados, &[&l.caminho("base")]).unwrap();
    let lista = ok(rodar_em(&l.dados, &["textos", "listar"]));
    let primeiro = lista.as_array().unwrap().first().expect("textos").clone();
    assert_eq!(primeiro["estado"], "padrao");
    let arquivo = primeiro["arquivo"].as_str().unwrap().to_string();

    erro(
        &rodar_em(&l.dados, &["textos", "exportar", "nao/existe.md"]),
        Codigo::NaoEncontrado,
    );
    let t = ok(rodar_em(&l.dados, &["textos", "exportar", &arquivo]));
    assert_eq!(t["texto"], t["padrao"]);
    // Em texto, só o conteúdo.
    let r = textos::exportar_texto(&l.dados, &arquivo).unwrap();
    assert_eq!(r.texto, t["texto"].as_str().unwrap());

    // No padrão, restaurar não tem o que fazer.
    let r = ok(rodar_em(&l.dados, &["textos", "restaurar", &arquivo]));
    assert_eq!(r["estado"], "padrao");

    let caminho = l.raiz.join("base").join(&arquivo);
    std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
    std::fs::write(&caminho, "texto editado\n").unwrap();
    let t = ok(rodar_em(&l.dados, &["textos", "exportar", &arquivo]));
    assert_eq!(
        (t["texto"].as_str(), t["estado"].as_str()),
        (Some("texto editado\n"), Some("editado"))
    );
    let m = erro(
        &rodar_em(&l.dados, &["textos", "restaurar", &arquivo]),
        Codigo::ConfirmacaoNecessaria,
    );
    assert!(m.contains("Apagaria a cópia"), "{m}");
    assert!(caminho.is_file());
    let r = ok(rodar_em(
        &l.dados,
        &["textos", "restaurar", &arquivo, "--confirmar"],
    ));
    assert_eq!(r["estado"], "padrao");
    assert!(!caminho.exists());
}

#[test]
fn grupos_novos_no_esquema() {
    let l = local();
    let e = ok(rodar_em(&l.dados, &["esquema"]));
    let texto = e.to_string();
    for nome in [
        "\"base\"",
        "\"clones\"",
        "\"textos\"",
        "\"primeiro-uso\"",
        "\"trocar\"",
    ] {
        assert!(texto.contains(nome), "{nome}");
    }
}
