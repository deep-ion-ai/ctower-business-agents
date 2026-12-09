use serde_json::Value;

use super::*;

struct Execucao {
    codigo: i32,
    saida: String,
    erros: String,
}

fn rodar_em(dados: &DiretorioDados, args: &[&str]) -> Execucao {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let d = dados.clone();
    let codigo = rodar_com(GRUPOS, &args, move || Ok(d), &mut o, &mut e);
    Execucao {
        codigo,
        saida: String::from_utf8(o).unwrap(),
        erros: String::from_utf8(e).unwrap(),
    }
}

fn json(e: &Execucao) -> Value {
    serde_json::from_str(&e.saida).unwrap_or_else(|err| panic!("{err}: {}", e.saida))
}

fn dados() -> (tempfile::TempDir, DiretorioDados) {
    let dir = tempfile::tempdir().unwrap();
    let dados = DiretorioDados::em(dir.path().join("dados"));
    (dir, dados)
}

#[test]
fn ajuda_geral_do_grupo_e_da_acao() {
    let (_d, dados) = dados();
    for args in [&[][..], &["--help"], &["-h"]] {
        let e = rodar_em(&dados, args);
        assert_eq!(e.codigo, 0);
        assert!(e.saida.contains("cba admin <grupo> <ação>"), "{}", e.saida);
        assert!(e.saida.contains("app"), "{}", e.saida);
        assert!(e.saida.contains("esquema"), "{}", e.saida);
    }
    let e = rodar_em(&dados, &["app", "--help"]);
    assert_eq!(e.codigo, 0);
    assert!(e.saida.contains("situacao"), "{}", e.saida);
    let e = rodar_em(&dados, &["app", "situacao", "--help"]);
    assert_eq!(e.codigo, 0);
    assert!(e.saida.starts_with("cba admin app situacao"), "{}", e.saida);
    // A ajuda não abre o diretório de dados.
    assert!(!dados.raiz().exists());
    let e = rodar_em(&dados, &["--help", "--json"]);
    assert_eq!(json(&e)["ok"], true);
    assert!(
        json(&e)["dados"]["ajuda"]
            .as_str()
            .unwrap()
            .contains("Grupos")
    );
}

#[test]
fn esquema_descreve_todos_os_grupos_e_codigos() {
    let (_d, dados) = dados();
    let e = rodar_em(&dados, &["esquema", "--json"]);
    assert_eq!(e.codigo, 0, "{}", e.erros);
    let v = json(&e);
    assert_eq!(v["ok"], true);
    let esquema = &v["dados"];
    assert_eq!(esquema["formato"], ajuda::FORMATO_DO_ESQUEMA);
    assert_eq!(esquema["versao"], cba_core::VERSAO);
    let grupos = esquema["grupos"].as_array().unwrap();
    assert_eq!(grupos.len(), GRUPOS.len());
    for (g, gv) in GRUPOS.iter().zip(grupos) {
        assert_eq!(gv["nome"], g.nome);
        let acoes = gv["acoes"].as_array().unwrap();
        assert_eq!(acoes.len(), g.acoes.len());
        for (a, av) in g.acoes.iter().zip(acoes) {
            assert_eq!(av["nome"], a.nome);
            assert_eq!(av["comando"], format!("cba admin {} {}", g.nome, a.nome));
            assert!(!a.descricao.is_empty() && !a.retorno.is_empty());
        }
    }
    let codigos: Vec<i64> = esquema["codigos_de_saida"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["codigo"].as_i64().unwrap())
        .collect();
    assert_eq!(codigos, [0, 1, 3, 4, 5]);
    // Sem --json, o esquema sai como JSON puro (ele já é a descrição).
    let e = rodar_em(&dados, &["esquema"]);
    let puro: Value = serde_json::from_str(&e.saida).unwrap();
    assert_eq!(&puro, esquema);
}

#[test]
fn app_situacao_em_texto_e_em_json() {
    let (_d, dados) = dados();
    let e = rodar_em(&dados, &["app", "situacao"]);
    assert_eq!(e.codigo, 0, "{}", e.erros);
    assert!(
        e.saida.contains("Base de conhecimento: não escolhida"),
        "{}",
        e.saida
    );
    assert!(
        e.saida.contains("Projetos: nenhum cadastrado"),
        "{}",
        e.saida
    );
    assert!(e.saida.contains("Conexões: 0"), "{}", e.saida);

    let e = rodar_em(&dados, &["--json", "app", "situacao"]);
    assert_eq!(e.codigo, 0, "{}", e.erros);
    let v = json(&e);
    assert_eq!(v["ok"], true);
    let d = &v["dados"];
    assert_eq!(d["versao"], cba_core::VERSAO);
    assert_eq!(d["base"], Value::Null);
    assert_eq!(d["conexoes"], 0);
    assert_eq!(d["projetos"], serde_json::json!([]));
    assert!(d["comandoNoTerminal"].is_object());
    assert_eq!(
        d["diretorioDados"].as_str().unwrap(),
        dados.raiz().to_string_lossy()
    );
}

#[test]
fn erros_de_uso_saem_com_1_e_nunca_com_2() {
    let (_d, dados) = dados();
    let casos: &[&[&str]] = &[
        &["nada"],
        &["app", "nada"],
        &["app", "situacao", "extra"],
        &["app", "situacao", "--opcao"],
        &["app", "situacao", "--token", "x"],
        &["app", "situacao", "--confirmar"],
        &["esquema", "x"],
    ];
    for args in casos {
        let e = rodar_em(&dados, args);
        assert_eq!(e.codigo, 1, "{args:?}");
        assert!(e.erros.starts_with("erro: "), "{args:?}: {}", e.erros);
        assert!(e.saida.is_empty(), "{args:?}");
        let mut com_json = args.to_vec();
        com_json.push("--json");
        let e = rodar_em(&dados, &com_json);
        assert_eq!(e.codigo, 1, "{args:?}");
        let v = json(&e);
        assert_eq!(v["ok"], false);
        assert_eq!(v["erro"]["codigo"], "uso", "{args:?}");
        assert!(v["erro"]["mensagem"].as_str().unwrap().contains("--help"));
    }
}

#[test]
fn sem_diretorio_de_dados_e_falha_externa() {
    let args = vec!["app".to_string(), "situacao".into(), "--json".into()];
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let codigo = rodar_com(
        GRUPOS,
        &args,
        || Err(io::Error::other("sem pasta")),
        &mut o,
        &mut e,
    );
    assert_eq!(codigo, 5);
    let v: Value = serde_json::from_slice(&o).unwrap();
    assert_eq!(v["erro"]["codigo"], "falha_externa");
}
