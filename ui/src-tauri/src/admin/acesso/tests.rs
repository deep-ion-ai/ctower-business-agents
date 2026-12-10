use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cba_repos::chaveiro::{ChaveiroMemoria, conta_global, conta_propria, token_do_repositorio};
use cba_repos::{OrigemToken, RepositorioCodigo, Secret};
use serde_json::Value;

use super::super::registro::ler_entrada;
use super::super::saida::json_do_resultado;
use super::*;

fn entrada(acao: &str, args: &[&str]) -> Result<Entrada, ErroAdmin> {
    let a = GRUPO.acoes.iter().find(|a| a.nome == acao).unwrap();
    let args: Vec<String> = args.iter().map(|x| x.to_string()).collect();
    ler_entrada(a, &args, &format!("cba admin acesso {acao}"))
}

fn dados() -> (tempfile::TempDir, DiretorioDados) {
    let d = tempfile::tempdir().unwrap();
    let dados = DiretorioDados::em(d.path().join("dados"));
    (d, dados)
}

fn script(dir: &Path, nome: &str, corpo: &str) -> PathBuf {
    let p = dir.join(nome);
    std::fs::write(&p, format!("#!/bin/sh\n{corpo}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// O token vem de uma variável de ambiente própria do teste.
fn com_token(var: &str, valor: &str) {
    // SAFETY: cada teste usa uma variável só sua.
    unsafe { std::env::set_var(var, valor) };
}

fn erro(r: Resultado) -> ErroAdmin {
    r.unwrap_err()
}

fn json(r: &Resultado) -> Value {
    json_do_resultado(r)
}

#[test]
fn token_guardado_pelo_cli_e_o_que_o_clone_le_e_nunca_aparece_na_saida() {
    let (_d, dados) = dados();
    let c = ChaveiroMemoria::default();
    com_token("CBA_T497_A", "ghp-segredo-do-cli-497");

    let r = token_com(
        &dados,
        &c,
        &entrada("token", &["github.com", "--credencial-env", "CBA_T497_A"]).unwrap(),
    );
    let saida = r.as_ref().unwrap();
    assert_eq!(saida.dados["guardado"], true);
    assert_eq!(saida.dados["origem"], "chaveiro");
    // O mesmo que o clone, o sync de issues e a publicação leem.
    let repo = RepositorioCodigo {
        caminho: "dono/app".into(),
        token: OrigemToken::Global,
        ..Default::default()
    };
    assert_eq!(
        token_do_repositorio(&repo, &c).unwrap().unwrap().expose(),
        "ghp-segredo-do-cli-497"
    );

    let lista = listar(&dados, &c);
    let tudo = format!(
        "{}{}{}{}",
        json(&r),
        saida.texto,
        json(&lista),
        lista.as_ref().unwrap().texto
    );
    assert!(!tudo.contains("ghp-segredo"), "{tudo}");
    let hosts = &json(&lista)["dados"]["hosts"];
    assert_eq!(hosts[0]["host"], "github.com");
    assert_eq!(hosts[0]["token"]["guardado"], true);
    assert_eq!(hosts[0]["token"]["origem"], "chaveiro");
    // Nada do que o CLI grava em disco tem o token.
    for e in walk(dados.raiz()) {
        let t = std::fs::read_to_string(&e).unwrap_or_default();
        assert!(!t.contains("ghp-segredo"), "{}", e.display());
    }
}

fn walk(p: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let c = e.path();
            if c.is_dir() {
                v.extend(walk(&c));
            } else {
                v.push(c);
            }
        }
    }
    v
}

#[test]
fn token_como_argumento_e_recusado() {
    for a in ["--token", "--credencial", "--senha"] {
        let e = entrada("token", &["github.com", a, "ghp-x"]).unwrap_err();
        assert_eq!(e.codigo, Codigo::Uso, "{a}");
        assert!(e.mensagem.contains("--credencial-stdin"), "{}", e.mensagem);
        assert!(!e.mensagem.contains("ghp-x"));
    }
}

#[test]
fn uma_forma_por_vez_no_token() {
    let (_d, dados) = dados();
    let c = ChaveiroMemoria::default();
    com_token("CBA_T497_B", "ghp-b");
    let casos: &[&[&str]] = &[
        &["github.com"],
        &[
            "github.com",
            "--comando",
            "echo x",
            "--credencial-env",
            "CBA_T497_B",
        ],
        &["github.com", "apagar", "--comando", "echo x"],
        &["github.com", "apagar", "--credencial-env", "CBA_T497_B"],
        &["github.com", "apague"],
    ];
    for args in casos {
        let e = erro(token_com(&dados, &c, &entrada("token", args).unwrap()));
        assert_eq!(e.codigo, Codigo::Uso, "{args:?}: {}", e.mensagem);
    }
    assert!(c.ler(&conta_global("github.com")).unwrap().is_none());
    // Host com esquema ou caminho: validação, sem mexer em nada.
    for h in ["https://github.com", "github.com/dono", "", "git hub"] {
        let e = erro(token_com(
            &dados,
            &c,
            &entrada("token", &[h, "--comando", "echo x"]).unwrap(),
        ));
        assert_eq!(e.codigo, Codigo::Validacao, "{h}: {}", e.mensagem);
    }
}

#[test]
fn comando_substitui_o_token_e_o_token_substitui_o_comando() {
    let (_d, dados) = dados();
    let c = ChaveiroMemoria::default();
    com_token("CBA_T497_C", "glpat-c");
    let host = "gitlab.empresa.com";
    token_com(
        &dados,
        &c,
        &entrada("token", &[host, "--credencial-env", "CBA_T497_C"]).unwrap(),
    )
    .unwrap();
    let r = token_com(
        &dados,
        &c,
        &entrada("token", &[host, "--comando", "pass show gitlab | head -1"]).unwrap(),
    )
    .unwrap();
    assert_eq!(r.dados["guardado"], false);
    assert_eq!(r.dados["origem"], "comando");
    // O texto do comando não sai (pode carregar um segredo).
    assert!(!r.texto.contains("pass show") && !r.dados.to_string().contains("pass show"));
    let e = erro(token_com(
        &dados,
        &c,
        &entrada("token", &[host, "--comando", "  "]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::Validacao);

    let r = token_com(
        &dados,
        &c,
        &entrada("token", &[host, "--credencial-env", "CBA_T497_C"]).unwrap(),
    )
    .unwrap();
    assert_eq!(r.dados["origem"], "chaveiro");
    assert!(
        cba_repos::chaveiro::comando_global(host, &c)
            .unwrap()
            .is_none()
    );
    // Host fora da lista das telas: o aviso diz como acrescentá-lo.
    assert!(r.avisos.iter().any(|a| a.contains("host adicionar")));
}

#[test]
fn apagar_exige_confirmar_e_apaga_token_e_comando() {
    let (_d, dados) = dados();
    let c = ChaveiroMemoria::default();
    com_token("CBA_T497_D", "ghp-d");
    token_com(
        &dados,
        &c,
        &entrada("token", &["github.com", "--credencial-env", "CBA_T497_D"]).unwrap(),
    )
    .unwrap();
    let e = erro(token_com(
        &dados,
        &c,
        &entrada("token", &["github.com", "apagar"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::ConfirmacaoNecessaria);
    assert_eq!(e.codigo.saida(), 1);
    assert!(e.mensagem.contains("Apagaria") && e.mensagem.contains("--confirmar"));
    assert!(c.ler(&conta_global("github.com")).unwrap().is_some());

    let r = token_com(
        &dados,
        &c,
        &entrada("token", &["github.com", "apagar", "--confirmar"]).unwrap(),
    )
    .unwrap();
    assert_eq!(r.dados["guardado"], false);
    assert_eq!(r.dados["origem"], "nenhuma");
    assert!(c.ler(&conta_global("github.com")).unwrap().is_none());
}

#[test]
fn host_adicionar_e_remover() {
    let (_d, dados) = dados();
    let c = ChaveiroMemoria::default();
    let r = host_com(
        &dados,
        &c,
        &entrada("host", &["adicionar", " GitLab.Empresa.com "]).unwrap(),
    )
    .unwrap();
    assert_eq!(r.dados["host"], "gitlab.empresa.com");
    assert_eq!(r.dados["forja"], "gitlab");
    let r = host_com(
        &dados,
        &c,
        &entrada(
            "host",
            &["adicionar", "ghe.empresa.com", "--forja", "github"],
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(r.dados["forja"], "github");
    let e = erro(host_com(
        &dados,
        &c,
        &entrada("host", &["adicionar", "x.com", "--forja", "bitbucket"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::Validacao);

    let lista = json(&listar(&dados, &c));
    let hosts: Vec<&str> = lista["dados"]["hosts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["host"].as_str().unwrap())
        .collect();
    assert_eq!(
        hosts,
        ["github.com", "gitlab.empresa.com", "ghe.empresa.com"]
    );
    assert_eq!(lista["dados"]["hosts"][1]["extra"], true);

    c.gravar(&conta_global("gitlab.empresa.com"), &Secret::new("glpat"))
        .unwrap();
    let e = erro(host_com(
        &dados,
        &c,
        &entrada("host", &["remover", "gitlab.empresa.com"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::ConfirmacaoNecessaria);
    assert!(
        c.ler(&conta_global("gitlab.empresa.com"))
            .unwrap()
            .is_some()
    );
    host_com(
        &dados,
        &c,
        &entrada("host", &["remover", "gitlab.empresa.com", "--confirmar"]).unwrap(),
    )
    .unwrap();
    assert!(
        c.ler(&conta_global("gitlab.empresa.com"))
            .unwrap()
            .is_none()
    );
    assert_eq!(acessos::hosts_cadastrados(&dados).unwrap().len(), 1);

    let e = erro(host_com(
        &dados,
        &c,
        &entrada("host", &["remover", "nao.existe.com", "--confirmar"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::NaoEncontrado);
    assert_eq!(e.codigo.saida(), 3);
    let e = erro(host_com(
        &dados,
        &c,
        &entrada("host", &["trocar", "x.com"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::Uso);
    let e = erro(host_com(
        &dados,
        &c,
        &entrada(
            "host",
            &["remover", "github.com", "--forja", "github", "--confirmar"],
        )
        .unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::Uso);
}

#[test]
fn token_de_repositorio_vale_so_para_ele_e_apaga_com_confirmar() {
    let (_d, dados) = dados();
    let c = ChaveiroMemoria::default();
    com_token("CBA_T497_E", "ghp-so-do-repo");
    c.gravar(&conta_global("github.com"), &Secret::new("ghp-do-host"))
        .unwrap();
    let r = token_repositorio_com(
        &dados,
        &c,
        &entrada(
            "token-repositorio",
            &["GitHub.com/dono/web", "--credencial-env", "CBA_T497_E"],
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(r.dados["repositorio"], "github.com/dono/web");
    assert_eq!(r.dados["origem"], "chaveiro");
    // Sem projeto que o cadastre: o aviso diz que o token espera um cadastro.
    assert!(r.avisos.iter().any(|a| a.contains("nenhum projeto")));
    let proprio = RepositorioCodigo {
        caminho: "dono/web".into(),
        token: OrigemToken::Proprio,
        ..Default::default()
    };
    assert_eq!(
        token_do_repositorio(&proprio, &c)
            .unwrap()
            .unwrap()
            .expose(),
        "ghp-so-do-repo"
    );
    assert!(!json(&Ok(r)).to_string().contains("ghp-so-do-repo"));

    let e = erro(token_repositorio_com(
        &dados,
        &c,
        &entrada("token-repositorio", &["github.com/dono/web", "apagar"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::ConfirmacaoNecessaria);
    token_repositorio_com(
        &dados,
        &c,
        &entrada(
            "token-repositorio",
            &["github.com/dono/web", "apagar", "--confirmar"],
        )
        .unwrap(),
    )
    .unwrap();
    assert!(c.ler(&conta_propria(&proprio)).unwrap().is_none());
    // O do host continua.
    assert!(c.ler(&conta_global("github.com")).unwrap().is_some());

    for ruim in [
        "github.com",
        "https://github.com/dono/web",
        "github.com/",
        "github.com/a b",
    ] {
        let e = erro(token_repositorio_com(
            &dados,
            &c,
            &entrada("token-repositorio", &[ruim, "apagar", "--confirmar"]).unwrap(),
        ));
        assert_eq!(e.codigo, Codigo::Validacao, "{ruim}");
    }
    // --comando não existe aqui.
    assert!(
        entrada(
            "token-repositorio",
            &["github.com/dono/web", "--comando", "echo x"]
        )
        .is_err()
    );
}

/// Um projeto que usa o host (repositório com token global e issues no GitLab)
/// e um repositório com token próprio.
fn cadastrar_projeto(dados: &DiretorioDados, pasta: &Path) {
    use cba_repos::{ForgeKind, GitlabConfig, TrackerConfig};
    let mut p = cba_index::Projeto::novo("Portal", [pasta]).unwrap();
    p.repositorios.codigo = vec![
        RepositorioCodigo {
            forja: ForgeKind::Gitlab,
            host: "gitlab.empresa.com".into(),
            caminho: "grupo/sub/portal-api".into(),
            token: OrigemToken::Global,
            ..Default::default()
        },
        RepositorioCodigo {
            host: "github.com".into(),
            caminho: "dono/web".into(),
            token: OrigemToken::Proprio,
            ..Default::default()
        },
    ];
    p.repositorios.tracker = Some(TrackerConfig::Gitlab(GitlabConfig {
        host: "gitlab.empresa.com".into(),
        path: "grupo/sub/portal-api".into(),
        ..Default::default()
    }));
    cba_index::Cadastro::em(dados.projetos())
        .cadastrar(&p)
        .unwrap();
}

#[test]
fn hosts_vem_dos_projetos_com_quem_usa_cada_um() {
    let (d, dados) = dados();
    let pasta = d.path().join("codigo");
    std::fs::create_dir_all(&pasta).unwrap();
    cadastrar_projeto(&dados, &pasta);
    let c = ChaveiroMemoria::default();
    c.gravar(&conta_global("gitlab.empresa.com"), &Secret::new("glpat-1"))
        .unwrap();
    c.gravar(
        &conta_propria(&RepositorioCodigo {
            caminho: "dono/web".into(),
            ..Default::default()
        }),
        &Secret::new("ghp-web"),
    )
    .unwrap();

    let r = listar(&dados, &c);
    let v = json(&r);
    let hosts = v["dados"]["hosts"].as_array().unwrap();
    assert_eq!(hosts.len(), 2);
    assert_eq!(hosts[0]["host"], "github.com");
    assert_eq!(hosts[0]["token"]["origem"], "nenhuma");
    // O repositório com token próprio não conta como uso do token do host.
    assert_eq!(hosts[0]["usos"].as_array().unwrap().len(), 0);
    let gl = &hosts[1];
    assert_eq!(gl["host"], "gitlab.empresa.com");
    assert_eq!(gl["forja"], "gitlab");
    assert_eq!(gl["extra"], false);
    assert_eq!(gl["token"]["guardado"], true);
    let usos: Vec<&str> = gl["usos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["rotulo"].as_str().unwrap())
        .collect();
    assert_eq!(usos, ["portal-api", "issues"]);
    let repos = v["dados"]["repositorios"].as_array().unwrap();
    assert_eq!(repos.len(), 1);
    assert_eq!(repos[0]["repositorio"], "github.com/dono/web");
    assert_eq!(repos[0]["projeto"], "portal");
    assert_eq!(repos[0]["token"]["guardado"], true);
    let texto = r.unwrap().texto;
    assert!(
        texto.contains("usado por Portal (portal-api), Portal (issues)"),
        "{texto}"
    );
    assert!(!v.to_string().contains("glpat-1") && !texto.contains("ghp-web"));
}

fn fake_gh(dir: &Path, corpo: &str) -> Ferramentas {
    Ferramentas {
        gh: script(dir, "gh", corpo),
        chaveiro: Arc::new(ChaveiroMemoria::default()),
        ..Default::default()
    }
}

#[test]
fn testar_host_ok_guarda_o_resultado_sem_o_token() {
    let (d, dados) = dados();
    let f = fake_gh(
        d.path(),
        r#"[ "$GH_TOKEN" = "ghp-bom" ] || { echo "Bad credentials (HTTP 401)" >&2; exit 1; }
printf 'HTTP/2.0 200 OK\ngithub-authentication-token-expiration: 2027-03-01 00:00:00 UTC\n\n{"login":"ana"}'"#,
    );
    f.chaveiro
        .gravar(&conta_global("github.com"), &Secret::new("ghp-bom"))
        .unwrap();
    let r = testar_com(&dados, &f, &entrada("testar", &["github.com"]).unwrap()).unwrap();
    assert_eq!(r.dados["ok"], true);
    assert_eq!(r.dados["host"], "github.com");
    assert_eq!(r.dados["usuario"], "ana");
    assert_eq!(r.dados["expira"], "2027-03-01");
    assert!(r.texto.contains("ana") && r.texto.contains("2027-03-01"));
    assert!(!r.texto.contains("ghp-bom") && !r.dados.to_string().contains("ghp-bom"));
    // O resultado ficou guardado, como no Testar da tela.
    let lista = json(&listar(&dados, f.chaveiro.as_ref()));
    assert_eq!(lista["dados"]["hosts"][0]["token"]["teste"]["ok"], true);
}

#[test]
fn testar_separa_token_recusado_de_host_inacessivel_e_de_sem_token() {
    let (d, dados) = dados();
    // Sem token: não encontrado (3), sem chamar a forja.
    let f = fake_gh(d.path(), "exit 99");
    let e = erro(testar_com(
        &dados,
        &f,
        &entrada("testar", &["github.com"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::NaoEncontrado);
    assert_eq!(e.codigo.saida(), 3);
    assert!(
        e.mensagem.contains("nenhum token guardado"),
        "{}",
        e.mensagem
    );

    // Token recusado pela API: código 5 e "token recusado pela API do GitHub".
    let f = fake_gh(
        d.path(),
        r#"echo "gh: Bad credentials ($GH_TOKEN) (HTTP 401)" >&2; exit 1"#,
    );
    f.chaveiro
        .gravar(&conta_global("github.com"), &Secret::new("ghp-ruim-497"))
        .unwrap();
    let recusado = erro(testar_com(
        &dados,
        &f,
        &entrada("testar", &["github.com"]).unwrap(),
    ));
    assert_eq!(recusado.codigo, Codigo::FalhaExterna);
    assert_eq!(recusado.codigo.saida(), 5);
    assert!(
        recusado
            .mensagem
            .starts_with("token recusado pela API do GitHub:"),
        "{}",
        recusado.mensagem
    );
    assert!(
        !recusado.mensagem.contains("ghp-ruim-497"),
        "{}",
        recusado.mensagem
    );

    // Host inacessível: também 5, com outra mensagem.
    let f2 = fake_gh(
        d.path(),
        r#"echo "error connecting to github.example.test: dial tcp: lookup github.example.test: no such host" >&2; exit 1"#,
    );
    f2.chaveiro
        .gravar(&conta_global("github.com"), &Secret::new("ghp-ok"))
        .unwrap();
    let inacessivel = erro(testar_com(
        &dados,
        &f2,
        &entrada("testar", &["github.com"]).unwrap(),
    ));
    assert_eq!(inacessivel.codigo, Codigo::FalhaExterna);
    assert!(
        inacessivel.mensagem.starts_with("host inacessível:"),
        "{}",
        inacessivel.mensagem
    );
    assert!(!inacessivel.mensagem.contains("token recusado"));

    // Sem a CLI da forja: falha externa que diz para instalar, não "recusado".
    let f3 = Ferramentas {
        gh: d.path().join("nao-existe"),
        chaveiro: f.chaveiro.clone(),
        ..Default::default()
    };
    let sem_cli = erro(testar_com(
        &dados,
        &f3,
        &entrada("testar", &["github.com"]).unwrap(),
    ));
    assert_eq!(sem_cli.codigo, Codigo::FalhaExterna);
    assert!(sem_cli.mensagem.contains("instale"), "{}", sem_cli.mensagem);
}

#[test]
fn testar_repositorio_com_o_token_que_ele_usa() {
    let (d, dados) = dados();
    let f = fake_gh(
        d.path(),
        r#"[ "$GH_TOKEN" = "ghp-repo" ] || { echo "gh: Bad credentials (HTTP 401)" >&2; exit 1; }
echo '{}'"#,
    );
    let alvo = ["--repositorio", "github.com/dono/web"];
    // Repositório avulso sem token próprio: usa o do host (não há) e o git
    // falha por não achar o repositório; o importante é o caminho do token.
    f.chaveiro
        .gravar(
            &conta_propria(&RepositorioCodigo {
                caminho: "dono/web".into(),
                ..Default::default()
            }),
            &Secret::new("ghp-repo"),
        )
        .unwrap();
    let repo = acessos::repositorio_para_teste(
        &dados,
        f.chaveiro.as_ref(),
        &AlvoToken {
            host: "github.com".into(),
            caminho: Some("dono/web".into()),
        },
    )
    .unwrap();
    assert_eq!(repo.token, OrigemToken::Proprio);

    // Aponta o clone para um repositório local, sem rede.
    let origem_git = d.path().join("origem.git");
    let git = |args: &[&str], dir: &Path| {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(dir)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .status()
                .unwrap()
                .success()
        )
    };
    std::fs::create_dir_all(&origem_git).unwrap();
    git(&["init", "--bare", "-q"], &origem_git);
    let r = acessos::testar_repositorio(
        &dados,
        &f,
        &RepositorioCodigo {
            url_clone: format!("file://{}", origem_git.display()),
            ..repo
        },
    )
    .unwrap();
    assert!(r.ok, "{:?}", r.mensagem);

    // Pelo comando: o recusado vira "token recusado pela API do GitHub".
    f.chaveiro
        .gravar(
            &conta_propria(&RepositorioCodigo {
                caminho: "dono/web".into(),
                ..Default::default()
            }),
            &Secret::new("ghp-vencido"),
        )
        .unwrap();
    let e = erro(testar_com(&dados, &f, &entrada("testar", &alvo).unwrap()));
    assert_eq!(e.codigo, Codigo::FalhaExterna);
    assert!(
        e.mensagem.starts_with("token recusado pela API do GitHub:"),
        "{}",
        e.mensagem
    );
    assert!(!e.mensagem.contains("ghp-vencido"));
}

#[test]
fn testar_repositorio_que_usa_token_proprio_ausente_e_nao_encontrado() {
    let (d, dados) = dados();
    let pasta = d.path().join("codigo");
    std::fs::create_dir_all(&pasta).unwrap();
    cadastrar_projeto(&dados, &pasta);
    let f = fake_gh(d.path(), "exit 99");
    let e = erro(testar_com(
        &dados,
        &f,
        &entrada("testar", &["--repositorio", "github.com/dono/web"]).unwrap(),
    ));
    assert_eq!(e.codigo, Codigo::NaoEncontrado);
    assert!(
        e.mensagem.contains("token-repositorio github.com/dono/web"),
        "{}",
        e.mensagem
    );
}

#[test]
fn testar_pede_o_host_ou_o_repositorio() {
    let (_d, dados) = dados();
    let f = Ferramentas {
        chaveiro: Arc::new(ChaveiroMemoria::default()),
        ..Default::default()
    };
    for args in [&[][..], &["github.com", "--repositorio", "github.com/a/b"]] {
        let e = erro(testar_com(&dados, &f, &entrada("testar", args).unwrap()));
        assert_eq!(e.codigo, Codigo::Uso, "{args:?}");
    }
}

#[test]
fn o_esquema_marca_as_destrutivas_e_a_credencial() {
    let por_nome = |n: &str| GRUPO.acoes.iter().find(|a| a.nome == n).unwrap();
    assert!(por_nome("token").destrutiva && por_nome("host").destrutiva);
    assert_eq!(por_nome("token").credencial, Credencial::Opcional);
    assert_eq!(por_nome("testar").credencial, Credencial::Nenhuma);
    assert!(!por_nome("hosts").destrutiva);
}
