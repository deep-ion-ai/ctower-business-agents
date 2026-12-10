//! Testes do grupo `conexao` do `cba admin` (#494). Os que não tocam no
//! chaveiro rodam pelo `rodar_com`, como o processo real; os que guardam ou
//! apagam credencial chamam a lógica com um chaveiro em memória.

use std::sync::Arc;

use cba_repos::chaveiro::{Chaveiro, ChaveiroMemoria};
use cba_repos::{JiraConfig, RepositorioCodigo, Repositorios, TrackerConfig};
use serde_json::Value;

use super::*;
use crate::admin::registro::ler_entrada;
use crate::admin::saida::Codigo;
use crate::admin::{GRUPOS, rodar_com};
use crate::repositorios::salvar_repositorios;
use crate::teste_base::{PROJETO, cenario};

struct Execucao {
    codigo: i32,
    saida: String,
    erros: String,
}

/// `cba admin conexao <args>`.
fn rodar_em(dados: &DiretorioDados, args: &[&str]) -> Execucao {
    let mut todos: Vec<String> = vec!["conexao".into()];
    todos.extend(args.iter().map(|a| a.to_string()));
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
    serde_json::from_str(&e.saida).unwrap_or_else(|err| panic!("{err}: {}", e.saida))
}

fn dados() -> (tempfile::TempDir, DiretorioDados) {
    let dir = tempfile::tempdir().unwrap();
    let dados = DiretorioDados::em(dir.path().join("dados"));
    (dir, dados)
}

fn memoria() -> (Arc<ChaveiroMemoria>, Ferramentas) {
    let c = Arc::new(ChaveiroMemoria::default());
    let f = Ferramentas {
        chaveiro: c.clone(),
        ..Default::default()
    };
    (c, f)
}

fn campos(tipo: &str, nome: &str, endereco: &str) -> Campos {
    Campos {
        tipo: Some(tipo.into()),
        nome: Some(nome.into()),
        endereco: Some(endereco.into()),
        ..Default::default()
    }
}

fn erro(r: Resultado) -> ErroAdmin {
    r.unwrap_err()
}

fn dados_de(r: Resultado) -> Value {
    r.unwrap().dados
}

/// Jira e GitLab sem tocar no chaveiro (a credencial vem de um comando ou
/// nenhuma).
fn cria_jira_e_gitlab(dados: &DiretorioDados) {
    let e = rodar_em(
        dados,
        &[
            "criar",
            "--tipo",
            "jira",
            "--nome",
            "Jira da empresa",
            "--endereco",
            "https://jira.example.com/",
            "--opcao",
            "config_file=/tmp/jira.yml",
            "--credencial",
            "comando:echo token-ficticio",
            "--json",
        ],
    );
    assert_eq!(e.codigo, 0, "{}{}", e.saida, e.erros);
    let e = rodar_em(
        dados,
        &[
            "criar",
            "--tipo",
            "gitlab",
            "--nome",
            "GitLab interno",
            "--endereco",
            "https://GitLab.Example.com/",
            "--credencial",
            "nenhuma",
        ],
    );
    assert_eq!(e.codigo, 0, "{}{}", e.saida, e.erros);
}

#[test]
fn criar_jira_e_gitlab_pelo_cli_da_o_mesmo_que_a_tela() {
    let c = cenario();
    cria_jira_e_gitlab(&c.dados);

    // O mesmo cadastro, feito pela função que a tela chama.
    let (_d, pela_tela) = dados();
    let mut jira = Conexao {
        id: String::new(),
        nome: "Jira da empresa".into(),
        tipo: "jira".into(),
        endereco: "https://jira.example.com/".into(),
        credencial: FonteCredencial::Comando {
            cmd: "echo token-ficticio".into(),
        },
        opcoes: BTreeMap::new(),
    };
    jira.opcoes
        .insert("config_file".into(), "/tmp/jira.yml".into());
    let gitlab = Conexao {
        id: String::new(),
        nome: "GitLab interno".into(),
        tipo: "gitlab".into(),
        endereco: "https://GitLab.Example.com/".into(),
        credencial: FonteCredencial::Nenhuma,
        opcoes: BTreeMap::new(),
    };
    conexoes::salvar(&pela_tela, jira).unwrap();
    conexoes::salvar(&pela_tela, gitlab).unwrap();
    let do_cli = conexoes::conexoes(&c.dados).unwrap();
    assert_eq!(do_cli, conexoes::conexoes(&pela_tela).unwrap());
    assert_eq!(do_cli[0].id, "jira-da-empresa");
    assert_eq!(do_cli[1].endereco, "gitlab.example.com");

    // E um projeto usa as duas, como na tela.
    let r = salvar_repositorios(
        &c.dados,
        PROJETO,
        Repositorios {
            codigo: vec![RepositorioCodigo {
                caminho: "g/fat".into(),
                url_clone: "https://gitlab.example.com/g/fat.git".into(),
                conexao: "gitlab-interno".into(),
                ..Default::default()
            }],
            tracker: Some(TrackerConfig::Jira(JiraConfig {
                project_key: "FAT".into(),
                conexao: "jira-da-empresa".into(),
                ..Default::default()
            })),
            docs: None,
        },
    )
    .unwrap();
    assert_eq!(r.codigo[0].host, "gitlab.example.com");
    let Some(TrackerConfig::Jira(j)) = &r.tracker else {
        panic!("sem Jira");
    };
    assert_eq!(j.url, "https://jira.example.com");
    assert_eq!(j.config_file, "/tmp/jira.yml");

    // `listar` e `mostrar` dizem quem usa.
    let e = rodar_em(&c.dados, &["mostrar", "gitlab-interno", "--json"]);
    assert_eq!(e.codigo, 0, "{}", e.erros);
    let v = json(&e);
    let usos = &v["dados"]["usos"];
    assert_eq!(usos[0]["projeto"], PROJETO);
    assert_eq!(usos[0]["onde"], "código g/fat");
    let e = rodar_em(&c.dados, &["listar"]);
    assert_eq!(e.codigo, 0);
    assert!(e.saida.contains("Faturamento Exemplo"), "{}", e.saida);
    assert!(e.saida.contains("Jira da empresa (jira-da-empresa)"));
}

#[test]
fn opcoes_invalidas_para_o_tipo_sao_recusadas_com_codigo_1() {
    let (_d, dados) = dados();
    let casos: &[(&[&str], &str)] = &[
        (
            &["--tipo", "svn", "--nome", "X", "--endereco", "h"],
            "tipo de conexão desconhecido",
        ),
        (
            &[
                "--tipo",
                "gitlab",
                "--nome",
                "X",
                "--endereco",
                "gitlab.example.com",
                "--opcao",
                "cor=azul",
                "--credencial",
                "nenhuma",
            ],
            "opção desconhecida para GitLab: cor",
        ),
        (
            &[
                "--tipo",
                "postgres",
                "--nome",
                "X",
                "--endereco",
                "db.example.com:5432/app",
                "--opcao",
                "usuario=app",
                "--opcao",
                "tempo_limite_s=abc",
                "--credencial",
                "nenhuma",
            ],
            "número inteiro entre 1 e 600",
        ),
        (
            &[
                "--tipo",
                "jira",
                "--nome",
                "X",
                "--endereco",
                "https://jira.example.com",
                "--credencial",
                "cli",
            ],
            "não aceita a credencial",
        ),
        (
            &[
                "--tipo",
                "gitlab",
                "--nome",
                "X",
                "--endereco",
                "gitlab.example.com",
                "--credencial",
                "magica",
            ],
            "fonte de credencial desconhecida",
        ),
        (
            &[
                "--tipo",
                "gitlab",
                "--nome",
                "X",
                "--endereco",
                "gitlab.example.com",
                "--credencial",
                "comando:",
            ],
            "informe o comando",
        ),
        (
            &[
                "--tipo",
                "gitlab",
                "--nome",
                "  ",
                "--endereco",
                "gitlab.example.com",
                "--credencial",
                "nenhuma",
            ],
            "informe o nome",
        ),
        (
            &["--tipo", "jira", "--nome", "X", "--credencial", "nenhuma"],
            "",
        ),
        (
            &[
                "--tipo",
                "gitlab",
                "--nome",
                "X",
                "--endereco",
                "gitlab.example.com",
                "--opcao",
                "semigual",
            ],
            "chave=valor",
        ),
    ];
    for (args, trecho) in casos {
        let mut a = vec!["criar"];
        a.extend(args.iter().copied());
        a.push("--json");
        let e = rodar_em(&dados, &a);
        assert_eq!(e.codigo, 1, "{args:?}: {}", e.saida);
        let v = json(&e);
        assert_eq!(v["ok"], false);
        let msg = v["erro"]["mensagem"].as_str().unwrap();
        assert!(msg.contains(trecho), "{args:?}: {msg}");
    }
    assert!(conexoes::conexoes(&dados).unwrap().is_empty());
}

#[test]
fn nome_repetido_e_conflito_e_nao_cria() {
    let (_d, dados) = dados();
    cria_jira_e_gitlab(&dados);
    let e = rodar_em(
        &dados,
        &[
            "criar",
            "--tipo",
            "gitlab",
            "--nome",
            "gitlab INTERNO",
            "--endereco",
            "outro.example.com",
            "--credencial",
            "nenhuma",
            "--json",
        ],
    );
    assert_eq!(e.codigo, 4);
    assert_eq!(json(&e)["erro"]["codigo"], "conflito");
    assert_eq!(conexoes::conexoes(&dados).unwrap().len(), 2);
}

#[test]
fn editar_muda_so_o_que_foi_passado() {
    let (_d, dados) = dados();
    cria_jira_e_gitlab(&dados);
    let e = rodar_em(
        &dados,
        &[
            "editar",
            "jira-da-empresa",
            "--nome",
            "Jira corporativo",
            "--opcao",
            "config_file=",
            "--json",
        ],
    );
    assert_eq!(e.codigo, 0, "{}{}", e.saida, e.erros);
    let v = json(&e);
    assert_eq!(v["dados"]["conexao"]["nome"], "Jira corporativo");
    let c = &conexoes::conexoes(&dados).unwrap()[0];
    assert_eq!(c.id, "jira-da-empresa");
    assert_eq!(c.endereco, "https://jira.example.com");
    assert!(c.opcoes.is_empty());
    assert_eq!(
        c.credencial,
        FonteCredencial::Comando {
            cmd: "echo token-ficticio".into()
        }
    );

    let e = rodar_em(&dados, &["editar", "jira-da-empresa"]);
    assert_eq!(e.codigo, 1);
    assert!(e.erros.contains("nada a alterar"), "{}", e.erros);
    let e = rodar_em(&dados, &["editar", "nao-existe", "--nome", "x"]);
    assert_eq!(e.codigo, 3);
    let e = rodar_em(
        &dados,
        &["editar", "gitlab-interno", "--nome", "jira CORPORATIVO"],
    );
    assert_eq!(e.codigo, 4);
    let e = rodar_em(&dados, &["editar", "gitlab-interno", "--opcao", "cor=azul"]);
    assert_eq!(e.codigo, 1);
}

#[test]
fn conexao_em_uso_nao_muda_de_endereco_nem_e_removida() {
    let c = cenario();
    cria_jira_e_gitlab(&c.dados);
    salvar_repositorios(
        &c.dados,
        PROJETO,
        Repositorios {
            codigo: vec![RepositorioCodigo {
                caminho: "g/fat".into(),
                url_clone: "https://gitlab.example.com/g/fat.git".into(),
                conexao: "gitlab-interno".into(),
                ..Default::default()
            }],
            tracker: None,
            docs: None,
        },
    )
    .unwrap();

    // Endereço: recusado, com os projetos nos detalhes. Nome: pode.
    let e = rodar_em(
        &c.dados,
        &[
            "editar",
            "gitlab-interno",
            "--endereco",
            "outro.example.com",
            "--json",
        ],
    );
    assert_eq!(e.codigo, 4);
    let v = json(&e);
    assert!(
        v["erro"]["mensagem"]
            .as_str()
            .unwrap()
            .contains("Faturamento Exemplo")
    );
    assert_eq!(v["erro"]["detalhes"]["usos"][0]["projeto"], PROJETO);
    let e = rodar_em(
        &c.dados,
        &["editar", "gitlab-interno", "--nome", "GitLab da empresa"],
    );
    assert_eq!(e.codigo, 0, "{}", e.erros);

    // Remover: recusado mesmo com --confirmar, listando os projetos.
    for args in [
        &["remover", "gitlab-interno", "--json"][..],
        &["remover", "gitlab-interno", "--confirmar", "--json"][..],
    ] {
        let e = rodar_em(&c.dados, args);
        assert_eq!(e.codigo, 4, "{}", e.saida);
        let v = json(&e);
        assert_eq!(v["erro"]["codigo"], "conflito");
        assert!(
            v["erro"]["mensagem"]
                .as_str()
                .unwrap()
                .contains("Faturamento Exemplo")
        );
        assert_eq!(v["erro"]["detalhes"]["usos"][0]["projeto"], PROJETO);
    }
    assert_eq!(conexoes::conexoes(&c.dados).unwrap().len(), 2);
}

#[test]
fn remover_exige_confirmar_e_apaga() {
    let (_d, dados) = dados();
    cria_jira_e_gitlab(&dados);
    let e = rodar_em(&dados, &["remover", "gitlab-interno"]);
    assert_eq!(e.codigo, 1);
    assert!(e.erros.contains("--confirmar"), "{}", e.erros);
    assert_eq!(conexoes::conexoes(&dados).unwrap().len(), 2);
    let e = rodar_em(&dados, &["remover", "nao-existe", "--confirmar"]);
    assert_eq!(e.codigo, 3);
    let e = rodar_em(
        &dados,
        &["remover", "gitlab-interno", "--confirmar", "--json"],
    );
    assert_eq!(e.codigo, 0, "{}{}", e.saida, e.erros);
    assert_eq!(json(&e)["dados"]["removida"], "gitlab-interno");
    assert_eq!(conexoes::conexoes(&dados).unwrap().len(), 1);
}

#[test]
fn remover_apaga_o_token_do_chaveiro() {
    let (_d, dados) = dados();
    let (chaveiro, f) = memoria();
    let s = Secret::new("ghp_ficticio_remocao");
    dados_de(criar_conexao(
        &dados,
        &f,
        campos("github", "GitHub", "github.com"),
        Some(s),
    ));
    assert!(chaveiro.ler("conexao:github").unwrap().is_some());
    let e = ler_entrada(&REMOVER, &["github".into(), "--confirmar".into()], "p").unwrap();
    remover_conexao(&dados, &f, "github", &e).unwrap();
    assert!(chaveiro.ler("conexao:github").unwrap().is_none());
}

#[test]
fn credencial_vai_para_o_chaveiro_e_nunca_para_a_saida() {
    let (_d, dados) = dados();
    let (chaveiro, f) = memoria();
    let valor = "glpat-ficticio-cli-494";

    // criar: sem --credencial, o valor pede a fonte chaveiro.
    let r = criar_conexao(
        &dados,
        &f,
        campos("gitlab", "GitLab", "gitlab.example.com"),
        Some(Secret::new(valor)),
    )
    .unwrap();
    assert_eq!(r.dados["credencialGuardada"], true);
    assert_eq!(r.dados["conexao"]["credencial"]["conta"], "conexao:gitlab");
    assert!(!r.dados.to_string().contains(valor));
    assert!(!r.texto.contains(valor));
    assert_eq!(
        chaveiro.ler("conexao:gitlab").unwrap().unwrap().expose(),
        valor
    );

    // credencial: troca o valor; listar e mostrar só dizem que há valor.
    let outro = "glpat-ficticio-trocado";
    let r = guardar_credencial(&dados, &f, "gitlab", &Secret::new(outro)).unwrap();
    assert!(!r.dados.to_string().contains(outro) && !r.texto.contains(outro));
    assert_eq!(
        chaveiro.ler("conexao:gitlab").unwrap().unwrap().expose(),
        outro
    );
    let lista = conexoes::listar(&dados, chaveiro.as_ref()).unwrap();
    let texto = serde_json::to_string(&lista).unwrap() + &resumo_em_linha(&lista[0]);
    assert!(!texto.contains(outro) && !texto.contains(valor), "{texto}");
    assert!(resumo_em_linha(&lista[0]).contains("valor guardado"));

    // editar também aceita um valor novo.
    let editada = editar_conexao(
        &dados,
        &f,
        "gitlab",
        Campos {
            nome: Some("GitLab da empresa".into()),
            ..Default::default()
        },
        Some(Secret::new("glpat-ficticio-editar")),
    )
    .unwrap();
    assert!(!editada.dados.to_string().contains("glpat-ficticio-editar"));
    assert_eq!(
        chaveiro.ler("conexao:gitlab").unwrap().unwrap().expose(),
        "glpat-ficticio-editar"
    );
}

#[test]
fn credencial_so_vale_para_fonte_chaveiro_e_conexao_que_existe() {
    let (_d, dados) = dados();
    let (chaveiro, f) = memoria();
    cria_jira_e_gitlab(&dados);
    let s = Secret::new("x-ficticio");

    let e = erro(guardar_credencial(&dados, &f, "gitlab-interno", &s));
    assert_eq!(e.codigo, Codigo::Validacao);
    assert!(
        e.mensagem.contains("--credencial chaveiro"),
        "{}",
        e.mensagem
    );
    let e = erro(guardar_credencial(&dados, &f, "nao-existe", &s));
    assert_eq!(e.codigo, Codigo::NaoEncontrado);
    // Criar com valor numa fonte que não é o chaveiro: recusado, nada criado.
    let mut c = campos("gitlab", "Outro", "outro.example.com");
    c.credencial = Some(FonteCredencial::Nenhuma);
    let e = erro(criar_conexao(&dados, &f, c, Some(s)));
    assert_eq!(e.codigo, Codigo::Validacao);
    assert_eq!(conexoes::conexoes(&dados).unwrap().len(), 2);
    assert!(chaveiro.ler("conexao:outro").unwrap().is_none());
}

#[test]
fn a_credencial_nao_e_aceita_como_argumento() {
    let (_d, dados) = dados();
    let e = rodar_em(
        &dados,
        &[
            "credencial",
            "gitlab",
            "--token",
            "glpat-no-argumento",
            "--json",
        ],
    );
    assert_eq!(e.codigo, 1);
    assert!(!e.saida.contains("glpat-no-argumento"), "{}", e.saida);
    assert!(e.saida.contains("--credencial-stdin"), "{}", e.saida);
    let e = rodar_em(&dados, &["credencial", "gitlab"]);
    assert_eq!(e.codigo, 1);
    assert!(e.erros.contains("falta a credencial"), "{}", e.erros);
}

#[test]
fn tipos_descrevem_campos_fontes_e_passos() {
    let (_d, dados) = dados();
    let e = rodar_em(&dados, &["tipos", "--json"]);
    assert_eq!(e.codigo, 0);
    let v = json(&e);
    let lista = v["dados"].as_array().unwrap();
    let tipos: Vec<&str> = lista.iter().map(|t| t["tipo"].as_str().unwrap()).collect();
    assert_eq!(tipos, ["github", "gitlab", "jira", "postgres", "mysql"]);
    let pg = &lista[3];
    assert!(pg["campos_opcoes"].as_array().unwrap().len() > 3);
    assert!(pg["fontes_aceitas"][0]["fonte"].is_string());
    assert!(!pg["passos_prontidao"].as_array().unwrap().is_empty());
    let e = rodar_em(&dados, &["tipos"]);
    assert!(e.saida.contains("--opcao tempo_limite_s="), "{}", e.saida);
    assert!(
        e.saida.contains("--credencial: chaveiro (padrão)"),
        "{}",
        e.saida
    );
}

#[test]
fn mostrar_e_listar_sem_conexoes() {
    let (_d, dados) = dados();
    let e = rodar_em(&dados, &["listar", "--json"]);
    assert_eq!(e.codigo, 0);
    assert_eq!(json(&e)["dados"], serde_json::json!([]));
    let e = rodar_em(&dados, &["listar"]);
    assert!(e.saida.contains("Nenhuma conexão"), "{}", e.saida);
    let e = rodar_em(&dados, &["mostrar", "nao-existe", "--json"]);
    assert_eq!(e.codigo, 3);
    assert_eq!(json(&e)["erro"]["codigo"], "nao_encontrado");
    let e = rodar_em(&dados, &["mostrar"]);
    assert_eq!(e.codigo, 1);
}

#[test]
fn o_esquema_traz_o_grupo_conexao() {
    let (_d, dados) = dados();
    let (mut o, mut er) = (Vec::new(), Vec::new());
    let d = dados.clone();
    let codigo = rodar_com(
        GRUPOS,
        &["esquema".into(), "--json".into()],
        move || Ok(d),
        &mut o,
        &mut er,
    );
    assert_eq!(codigo, 0);
    let v: Value = serde_json::from_slice(&o).unwrap();
    let g = v["dados"]["grupos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["nome"] == "conexao")
        .unwrap();
    let acoes: Vec<&str> = g["acoes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["nome"].as_str().unwrap())
        .collect();
    assert_eq!(
        acoes,
        [
            "tipos",
            "listar",
            "mostrar",
            "criar",
            "editar",
            "credencial",
            "testar",
            "remover"
        ]
    );
}

#[cfg(unix)]
mod testar {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::*;

    fn script(dir: &Path, nome: &str, corpo: &str) -> PathBuf {
        let p = dir.join(nome);
        std::fs::write(&p, format!("#!/bin/sh\n{corpo}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn glab(dir: &Path) -> PathBuf {
        script(
            dir,
            "glab",
            r#"case "$1 $2" in
"version ") echo "glab 1.48.0";;
"api version") [ "$GITLAB_TOKEN" = glpat-ficticio-testar ] && echo '{"version":"17.2.0"}' || { echo "401 Unauthorized" >&2; exit 1; };;
"api user") echo '{"username":"ana"}';;
*) exit 2;;
esac"#,
        )
    }

    #[test]
    fn testar_devolve_os_passos_e_sai_com_5_se_algum_falha() {
        let (dir, dados) = dados();
        let (chaveiro, mut f) = memoria();
        f.glab = glab(dir.path());
        dados_de(criar_conexao(
            &dados,
            &f,
            campos("gitlab", "GitLab", "gitlab.example.com"),
            Some(Secret::new("glpat-ficticio-testar")),
        ));

        // Pronta: sucesso, cada passo em `passos`.
        let r = testar_conexao(&dados, &f, "gitlab").unwrap();
        assert_eq!(r.dados["pronta"], true);
        let passos = r.dados["passos"].as_array().unwrap();
        assert!(passos.len() >= 4);
        assert!(passos.iter().all(|p| p["situacao"] == "ok"), "{passos:?}");
        assert!(r.texto.contains("17.2.0"), "{}", r.texto);

        // Token recusado: erro 5, com os passos e a orientação.
        chaveiro
            .gravar("conexao:gitlab", &Secret::new("glpat-recusado"))
            .unwrap();
        let e = erro(testar_conexao(&dados, &f, "gitlab"));
        assert_eq!(e.codigo, Codigo::FalhaExterna);
        assert_eq!(e.codigo.saida(), 5);
        let d = e.detalhes.as_ref().unwrap();
        assert_eq!(d["pronta"], false);
        let falhou = d["passos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["situacao"] == "falhou")
            .unwrap();
        assert_eq!(falhou["id"], "versao_servidor");
        assert!(falhou["orientacao"].is_string());
        assert!(e.mensagem.contains("Como resolver:"), "{}", e.mensagem);
        assert!(
            !e.mensagem.contains("glpat-recusado") && !d.to_string().contains("glpat-recusado")
        );

        let e = erro(testar_conexao(&dados, &f, "nao-existe"));
        assert_eq!(e.codigo, Codigo::NaoEncontrado);
    }
}
