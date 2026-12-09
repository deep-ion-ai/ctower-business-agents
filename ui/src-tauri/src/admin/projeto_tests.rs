//! Testes do grupo `projeto` do `cba admin` (#495). O que não toca no Claude
//! Code nem na rede roda pelo `rodar_com`, como o processo real; o ambiente, a
//! saúde e o descadastro chamam a lógica com a configuração do Claude numa
//! pasta temporária e ferramentas falsas.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use cba_index::Cadastro;
use cba_repos::providers::FonteCredencial;
use cba_session::clientes::{self, ErroExecucao, Plataforma};
use serde_json::Value;

use super::*;
use crate::admin::registro::ler_entrada;
use crate::admin::saida::{Codigo, json_do_resultado};
use crate::admin::{GRUPOS, rodar_com};
use crate::teste_base::copiar;

const ID_PROJETO: &str = "faturamento-exemplo";
const REMOTO: &str = "https://github.com/exemplo/faturamento.git";

struct Execucao {
    codigo: i32,
    saida: String,
    erros: String,
}

/// `cba admin projeto <args>`.
fn rodar_em(dados: &DiretorioDados, args: &[&str]) -> Execucao {
    let mut todos: Vec<String> = vec!["projeto".into()];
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
    serde_json::from_str(&e.saida).unwrap_or_else(|err| panic!("{err}: {}{}", e.saida, e.erros))
}

fn ok(e: Execucao) -> Value {
    assert_eq!(e.codigo, 0, "{}{}", e.saida, e.erros);
    json(&e)["dados"].clone()
}

/// A entrada de uma ação, lida como o processo lê.
fn entrada(acao: &Acao, args: &[&str]) -> Entrada {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    ler_entrada(acao, &args, "teste").unwrap()
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/faturamento-exemplo")
        .canonicalize()
        .unwrap()
}

/// Uma pasta temporária com o código (um clone git com remoto no GitHub), um
/// diretório de dados com a base escolhida e nada cadastrado.
struct Local {
    dir: tempfile::TempDir,
    codigo: PathBuf,
    dados: DiretorioDados,
}

fn git(pasta: &Path, args: &[&str]) {
    let s = Command::new("git")
        .args(args)
        .current_dir(pasta)
        .output()
        .unwrap();
    assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
}

fn local() -> Local {
    let dir = tempfile::tempdir().unwrap();
    let raiz = dunce::canonicalize(dir.path()).unwrap();
    let codigo = raiz.join("codigo").join("faturamento-exemplo");
    copiar(&fixture(), &codigo);
    git(&codigo, &["init", "-q", "-b", "main"]);
    git(&codigo, &["remote", "add", "origin", REMOTO]);
    let dados = com_base(&raiz, "cli");
    Local { dir, codigo, dados }
}

/// Um diretório de dados novo em `raiz/<nome>`, com a base escolhida.
fn com_base(raiz: &Path, nome: &str) -> DiretorioDados {
    let dados = DiretorioDados::em(raiz.join(nome).join("dados"));
    primeiro_uso::configurar_base(
        &dados,
        &primeiro_uso::Restricoes::default(),
        raiz.join(nome).join("base").to_str().unwrap(),
    )
    .unwrap();
    dados
}

/// A conexão GitHub (credencial no chaveiro) que os repositórios usam. O nome
/// (e o id) é só destes testes: o catálogo de conexões é do processo, e os
/// testes rodam juntos.
fn conexao_github(dados: &DiretorioDados) -> String {
    conexoes::salvar(
        dados,
        Conexao {
            id: String::new(),
            nome: "GitHub do cba admin projeto".into(),
            tipo: "github".into(),
            endereco: "https://github.com".into(),
            credencial: FonteCredencial::Chaveiro {
                conta: String::new(),
            },
            opcoes: BTreeMap::new(),
        },
    )
    .unwrap()
    .id
}

/// Ambiente falso do Claude Code: só o `CLAUDE_CONFIG_DIR`.
struct ComConfigDir(PathBuf);

impl clientes::Ambiente for ComConfigDir {
    fn plataforma(&self) -> Plataforma {
        Plataforma::atual()
    }
    fn var(&self, nome: &str) -> Option<OsString> {
        (nome == "CLAUDE_CONFIG_DIR").then(|| self.0.clone().into_os_string())
    }
    fn home(&self) -> Option<PathBuf> {
        Some(self.0.join("home-que-nao-deve-ser-usada"))
    }
    fn e_arquivo(&self, _: &Path) -> bool {
        unreachable!()
    }
    fn e_pasta(&self, _: &Path) -> bool {
        unreachable!()
    }
    fn nomes_na_pasta(&self, _: &Path) -> Vec<OsString> {
        unreachable!()
    }
    fn executar(&self, _: &Path, _: &[&str], _: Duration) -> Result<clientes::Saida, ErroExecucao> {
        unreachable!("o preparo não executa o claude")
    }
}

/// A configuração do Claude numa pasta temporária e as ferramentas padrão.
fn recursos(raiz: &Path) -> Recursos {
    let config = raiz.join("config-claude");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join(".claude.json"), "{}\n").unwrap();
    fs::write(config.join("settings.json"), "{}\n").unwrap();
    let exe = raiz.join(if cfg!(windows) { "cba.exe" } else { "cba" });
    Recursos {
        preparador: Preparador::do_ambiente(&ComConfigDir(config), exe).map_err(|e| e.to_string()),
        ferramentas: Ferramentas::default(),
    }
}

fn cadastrado(dados: &DiretorioDados) -> Option<cba_index::Projeto> {
    Cadastro::em(dados.projetos()).obter(ID_PROJETO).unwrap()
}

/// Cadastro mínimo pelo CLI: o nome e a pasta.
fn cadastra(l: &Local) {
    ok(rodar_em(
        &l.dados,
        &[
            "cadastrar",
            "--nome",
            "Faturamento Exemplo",
            "--pasta",
            l.codigo.to_str().unwrap(),
            "--json",
        ],
    ));
}

#[test]
fn simular_nao_grava_nada_e_mostra_a_previa_da_tela() {
    let l = local();
    let pasta = l.codigo.to_str().unwrap();
    let mut previa = ok(rodar_em(
        &l.dados,
        &[
            "cadastrar",
            "--nome",
            "Faturamento Exemplo",
            "--pasta",
            pasta,
            "--exclusao",
            "docs/**",
            "--simular",
            "--json",
        ],
    ));
    assert!(
        cadastrado(&l.dados).is_none(),
        "--simular gravou o cadastro"
    );
    assert!(
        Cadastro::em(l.dados.projetos())
            .listar()
            .unwrap()
            .is_empty(),
        "--simular gravou algo"
    );

    // A mesma prévia que a tela pede (só o tempo do inventário varia).
    let pedido = PedidoProjeto {
        nome: "Faturamento Exemplo".into(),
        pastas: vec![pasta.into()],
        exclusoes: vec!["docs/**".into()],
        ..Default::default()
    };
    let mut da_tela =
        serde_json::to_value(primeiro_uso::previa_projeto(&l.dados, &pedido).unwrap()).unwrap();
    for v in [&mut previa, &mut da_tela] {
        v["inventario"]["duracaoMs"] = Value::Null;
    }
    assert_eq!(previa, da_tela);
    assert_eq!(previa["pastas"][0]["remoto"], REMOTO);
    assert!(previa["inventario"]["analisados"].as_u64().unwrap() > 0);

    // Em texto, diz que nada foi gravado.
    let e = rodar_em(
        &l.dados,
        &["cadastrar", "--nome", "X", "--pasta", pasta, "--simular"],
    );
    assert_eq!(e.codigo, 0, "{}", e.erros);
    assert!(e.saida.contains("nada foi gravado"), "{}", e.saida);

    // editar --simular também não grava.
    cadastra(&l);
    let antes = cadastrado(&l.dados).unwrap();
    let previa = ok(rodar_em(
        &l.dados,
        &[
            "editar",
            ID_PROJETO,
            "--exclusao",
            "db/**",
            "--simular",
            "--json",
        ],
    ));
    assert_eq!(previa["exclusoes"], serde_json::json!(["db/**"]));
    assert_eq!(cadastrado(&l.dados).unwrap(), antes);
}

#[cfg(unix)]
mod ponta_a_ponta {
    use std::os::unix::fs::PermissionsExt;

    use std::sync::Arc;

    use cba_repos::chaveiro::{Chaveiro, ChaveiroMemoria};

    use super::*;

    fn script(dir: &Path, nome: &str, corpo: &str) -> PathBuf {
        let p = dir.join(nome);
        fs::write(&p, format!("#!/bin/sh\n{corpo}\n")).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    /// `gh` e `git` falsos que aceitam o token da conexão.
    fn ferramentas(dir: &Path, chaveiro: Arc<ChaveiroMemoria>) -> Ferramentas {
        Ferramentas {
            gh: script(
                dir,
                "gh",
                r#"case "$*" in --version) echo "gh version 2.60.0"; exit 0;; esac
[ "$GH_TOKEN" = ghp-ficticio-projeto ] || { echo "gh: Bad credentials (HTTP 401)" >&2; exit 1; }
case "$*" in
*) echo '{"login":"ana","has_issues":true,"full_name":"exemplo/faturamento","permissions":{"pull":true,"push":true,"admin":false}}';;
esac"#,
            ),
            git: script(
                dir,
                "git",
                r#"case "$*" in --version) echo "git version 2.45";; esac; exit 0"#,
            ),
            chaveiro,
            ..Default::default()
        }
    }

    /// O critério de aceite da #495: o projeto cadastrado só pelo CLI (pastas,
    /// repositório com conexão, rastreador, ambiente preparado) fica igual ao
    /// cadastrado pelas funções que a tela chama, e a Saúde do cadastro fica
    /// toda verde.
    #[test]
    fn cadastro_so_pelo_cli_fica_igual_ao_da_tela_e_a_saude_fica_verde() {
        let l = local();
        let raiz = dunce::canonicalize(l.dir.path()).unwrap();
        let pasta = l.codigo.to_str().unwrap();
        let gh = conexao_github(&l.dados);

        // Pelo CLI.
        cadastra(&l);
        let detectados = ok(rodar_em(
            &l.dados,
            &["repositorios", ID_PROJETO, "detectar", "--json"],
        ));
        assert_eq!(detectados[0]["remoto"], REMOTO);
        assert_eq!(detectados[0]["caminhoRepo"], "exemplo/faturamento");
        ok(rodar_em(
            &l.dados,
            &[
                "repositorios",
                ID_PROJETO,
                "definir",
                "--conexao",
                &gh,
                "--pasta",
                pasta,
                "--json",
            ],
        ));
        let r = ok(rodar_em(
            &l.dados,
            &[
                "rastreador",
                ID_PROJETO,
                "--conexao",
                &gh,
                "--chave",
                "exemplo/faturamento",
                "--json",
            ],
        ));
        assert_eq!(r["tracker"]["kind"], "github");

        // Pelas funções das telas, noutro diretório de dados, na mesma pasta.
        let tela = com_base(&raiz, "tela");
        assert_eq!(conexao_github(&tela), gh);
        primeiro_uso::cadastrar_projeto(
            &tela,
            &PedidoProjeto {
                nome: "Faturamento Exemplo".into(),
                pastas: vec![pasta.into()],
                ..Default::default()
            },
        )
        .unwrap();
        let mut repo = RepositorioCodigo::da_url(REMOTO).unwrap();
        repo.pasta = Some(l.codigo.clone());
        repo.conexao = gh.clone();
        repositorios::salvar_repositorios(
            &tela,
            ID_PROJETO,
            Repositorios {
                codigo: vec![repo],
                tracker: Some(TrackerConfig::Github(GithubConfig {
                    repo: "exemplo/faturamento".into(),
                    conexao: gh.clone(),
                })),
                docs: None,
            },
        )
        .unwrap();
        assert_eq!(cadastrado(&l.dados).unwrap(), cadastrado(&tela).unwrap());
        assert_eq!(
            serde_json::to_value(configuracoes::projeto_config(&l.dados, ID_PROJETO).unwrap())
                .unwrap(),
            serde_json::to_value(configuracoes::projeto_config(&tela, ID_PROJETO).unwrap())
                .unwrap()
        );

        // O ambiente pelo CLI, com a proteção, como a tela de preparo.
        let chaveiro = Arc::new(ChaveiroMemoria::default());
        let mut rec = recursos(&raiz);
        rec.ferramentas = ferramentas(&raiz, chaveiro.clone());
        let plano = ambiente_do_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&AMBIENTE, &[ID_PROJETO, "preparar", "--simular"]),
        )
        .unwrap();
        assert_eq!(plano.dados["preparo"]["gravado"], false);
        assert!(!l.codigo.join(".claude").exists(), "--simular gravou");
        let feito = ambiente_do_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&AMBIENTE, &[ID_PROJETO, "preparar", "--proteger"]),
        )
        .unwrap();
        assert_eq!(feito.dados["preparo"]["gravado"], true);
        assert_eq!(feito.dados["protecao"]["ligada"], true);
        let v = ambiente_do_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&AMBIENTE, &[ID_PROJETO, "verificar"]),
        )
        .unwrap();
        assert_eq!(v.dados["ambiente"]["pronto"], true, "{}", v.texto);

        // A credencial da conexão no chaveiro, como `cba admin conexao credencial`.
        conexoes::guardar_credencial(&l.dados, &gh, "ghp-ficticio-projeto", chaveiro.as_ref())
            .unwrap();
        // Como `Recursos::do_processo`.
        conexoes::carregar(&l.dados).unwrap();
        let s = saude_do_projeto(&l.dados, &rec, ID_PROJETO).unwrap();
        assert_eq!(s.dados["verde"], true, "{}", s.texto);
        assert_eq!(s.dados["pendencias"], 0);
        let ids: Vec<&str> = s.dados["itens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["codigo", "demandas", "leitura", "agente"]);

        // A prontidão passa; com o token recusado, sai com 5 e os passos.
        conexoes::carregar(&l.dados).unwrap();
        let pr = repositorios_do_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&REPOSITORIOS, &[ID_PROJETO, "prontidao"]),
        )
        .unwrap();
        assert_eq!(pr.dados["integracoes"].as_array().unwrap().len(), 2);
        chaveiro
            .gravar(
                &conexoes::conta_da_conexao(&gh),
                &cba_repos::Secret::new("ghp-recusado"),
            )
            .unwrap();
        conexoes::carregar(&l.dados).unwrap();
        let e = repositorios_do_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&REPOSITORIOS, &[ID_PROJETO, "prontidao"]),
        )
        .unwrap_err();
        assert_eq!(e.codigo.saida(), 5);
        assert!(e.detalhes.unwrap()["integracoes"].is_array());
        let s = saude_do_projeto(&l.dados, &rec, ID_PROJETO).unwrap();
        assert_eq!(s.dados["verde"], false);
        let codigo = &s.dados["itens"][0];
        assert_eq!(codigo["estado"], "problema");
        assert!(
            codigo["orientacao"]
                .as_str()
                .unwrap()
                .contains("repositorios faturamento-exemplo prontidao"),
            "{codigo}"
        );
    }

    #[test]
    fn descadastrar_exige_confirmar_e_desfaz_o_ambiente_antes() {
        let l = local();
        let raiz = dunce::canonicalize(l.dir.path()).unwrap();
        cadastra(&l);
        let rec = recursos(&raiz);
        ambiente_do_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&AMBIENTE, &[ID_PROJETO, "preparar", "--proteger"]),
        )
        .unwrap();
        assert!(
            l.codigo
                .join(".claude")
                .join("settings.local.json")
                .is_file()
        );

        // Sem --confirmar: código 1, diz o que faria, e nada muda.
        let e = descadastrar_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&DESCADASTRAR, &[ID_PROJETO]),
        )
        .unwrap_err();
        assert_eq!(e.codigo, Codigo::ConfirmacaoNecessaria);
        assert!(e.mensagem.contains("desfaz o ambiente"), "{}", e.mensagem);
        assert!(cadastrado(&l.dados).is_some());
        assert!(l.codigo.join(".claude").exists());

        let feito = descadastrar_projeto(
            &l.dados,
            &rec,
            ID_PROJETO,
            &entrada(&DESCADASTRAR, &[ID_PROJETO, "--confirmar"]),
        )
        .unwrap();
        assert!(cadastrado(&l.dados).is_none());
        // A proteção e o ambiente saíram antes do cadastro, como na tela.
        assert_eq!(
            feito.dados["ambiente"]["protecaoTirada"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(!l.codigo.join(".claude").exists());
        assert!(feito.dados["documentos"].is_string(), "{}", feito.dados);

        let e = rodar_em(&l.dados, &["descadastrar", ID_PROJETO, "--confirmar"]);
        assert_eq!(e.codigo, 3, "{}", e.erros);
    }
}

#[test]
fn ambiente_desfazer_exige_confirmar_e_opcoes_so_na_operacao_certa() {
    let l = local();
    let raiz = dunce::canonicalize(l.dir.path()).unwrap();
    cadastra(&l);
    let rec = recursos(&raiz);
    let rodar = |args: &[&str]| {
        let mut todos = vec![ID_PROJETO];
        todos.extend(args);
        ambiente_do_projeto(&l.dados, &rec, ID_PROJETO, &entrada(&AMBIENTE, &todos))
    };
    rodar(&["preparar"]).unwrap();
    let e = rodar(&["desfazer"]).unwrap_err();
    assert_eq!(e.codigo, Codigo::ConfirmacaoNecessaria);
    assert!(
        rodar(&["verificar"]).unwrap().dados["ambiente"]["pronto"] == true,
        "desfazer sem --confirmar mudou algo"
    );
    for args in [
        &["verificar", "--proteger"][..],
        &["desfazer", "--simular", "--confirmar"],
        &["preparar", "--confirmar"],
        &["consertar"],
    ] {
        assert_eq!(rodar(args).unwrap_err().codigo, Codigo::Uso, "{args:?}");
    }
    let feito = rodar(&["desfazer", "--confirmar"]).unwrap();
    assert_eq!(feito.dados["igualAoAntes"], true, "{:?}", feito.avisos);
    assert_eq!(
        rodar(&["verificar"]).unwrap().dados["ambiente"]["pronto"],
        false
    );
}

#[test]
fn saude_json_traz_cada_item_com_a_orientacao() {
    let l = local();
    let raiz = dunce::canonicalize(l.dir.path()).unwrap();
    cadastra(&l);
    let rec = recursos(&raiz);
    let r = saude_do_projeto(&l.dados, &rec, ID_PROJETO);
    let v = json_do_resultado(&r);
    assert_eq!(v["ok"], true);
    let d = &v["dados"];
    assert_eq!(d["projeto"], ID_PROJETO);
    assert_eq!(d["verde"], false);
    assert_eq!(d["pendencias"], 1, "{d}");
    let itens = d["itens"].as_array().unwrap();
    let por_id = |id: &str| itens.iter().find(|i| i["id"] == id).unwrap();
    for i in itens {
        for campo in ["estado", "titulo", "texto", "acao", "aba"] {
            assert!(i[campo].is_string(), "{campo} em {i}");
        }
        assert!(i.get("orientacao").is_some(), "{i}");
    }
    assert_eq!(por_id("leitura")["estado"], "ok");
    assert!(por_id("leitura")["orientacao"].is_null());
    let agente = por_id("agente");
    assert_eq!(agente["estado"], "problema");
    assert_eq!(
        agente["orientacao"],
        "cba admin projeto ambiente faturamento-exemplo preparar --proteger"
    );
    assert!(
        por_id("codigo")["orientacao"]
            .as_str()
            .unwrap()
            .contains("repositorios faturamento-exemplo definir --conexao"),
        "{}",
        por_id("codigo")
    );
    assert!(
        por_id("demandas")["orientacao"]
            .as_str()
            .unwrap()
            .contains("rastreador faturamento-exemplo --conexao")
    );
    // Os itens são os da tela (a regra é conferida nos casos compartilhados).
    let p = configuracoes::projeto_config(&l.dados, ID_PROJETO).unwrap();
    let a = analise::verificar_ambiente(&l.dados, rec.preparador().unwrap(), ID_PROJETO)
        .unwrap()
        .pronto;
    let da_tela = saude::itens_de_saude(
        &p,
        &saude::Conferencia::Pronta(a),
        &saude::Conferencia::Pronta(Prontidao::default()),
    );
    for (i, t) in itens.iter().zip(&da_tela) {
        assert_eq!(i["titulo"], t.titulo.as_str());
        assert_eq!(i["texto"], t.texto.as_str());
    }

    // Sem a configuração do Claude: o agente fica "não verificado" e o erro vai
    // para `erros` e os avisos.
    let sem = Recursos {
        preparador: Err("sem pasta do usuário".into()),
        ferramentas: Ferramentas::default(),
    };
    let s = saude_do_projeto(&l.dados, &sem, ID_PROJETO).unwrap();
    assert_eq!(
        s.dados["itens"][3]["titulo"],
        "Não foi possível verificar o agente"
    );
    assert_eq!(s.avisos.len(), 1, "{:?}", s.avisos);
}

#[test]
fn erros_tem_o_codigo_certo() {
    let l = local();
    let pasta = l.codigo.to_str().unwrap();
    // Projeto que não existe: 3, em toda ação com <id>.
    for args in [
        &["mostrar", "nao-existe"][..],
        &["editar", "nao-existe", "--exclusao", "x"],
        &["repositorios", "nao-existe", "detectar"],
        &["rastreador", "nao-existe", "--conexao", "x"],
        &["entregaveis", "nao-existe"],
        &["saude", "nao-existe"],
        &["mapear", "nao-existe"],
    ] {
        let e = rodar_em(&l.dados, args);
        assert_eq!(e.codigo, 3, "{args:?}: {}{}", e.saida, e.erros);
        assert!(e.erros.contains("cba admin projeto listar"), "{}", e.erros);
    }
    cadastra(&l);
    // Nome repetido: 4.
    let e = rodar_em(
        &l.dados,
        &[
            "cadastrar",
            "--nome",
            "Faturamento Exemplo",
            "--pasta",
            pasta,
            "--json",
        ],
    );
    assert_eq!(e.codigo, 4, "{}", e.saida);
    assert_eq!(json(&e)["erro"]["codigo"], "conflito");
    // Pasta relativa: validação (1).
    let e = rodar_em(
        &l.dados,
        &["cadastrar", "--nome", "Outro", "--pasta", "rel/x"],
    );
    assert_eq!(e.codigo, 1, "{}", e.erros);
    assert!(e.erros.contains("caminho completo"), "{}", e.erros);
    // Conexão que não existe: 3.
    for args in [
        &[
            "repositorios",
            ID_PROJETO,
            "definir",
            "--conexao",
            "nao-existe",
            "--pasta",
            pasta,
        ][..],
        &[
            "rastreador",
            ID_PROJETO,
            "--conexao",
            "nao-existe",
            "--chave",
            "a/b",
        ],
    ] {
        let e = rodar_em(&l.dados, args);
        assert_eq!(e.codigo, 3, "{args:?}: {}", e.erros);
        assert!(e.erros.contains("cba admin conexao listar"), "{}", e.erros);
    }
    let gh = conexao_github(&l.dados);
    // Repositório novo sem conexão, operação desconhecida, opção da outra
    // operação, nada a editar: uso (1).
    for args in [
        &["repositorios", ID_PROJETO, "definir", "--pasta", pasta][..],
        &["repositorios", ID_PROJETO, "consertar"],
        &["repositorios", ID_PROJETO, "prontidao", "--pasta", pasta],
        &["editar", ID_PROJETO],
        &["editar", ID_PROJETO, "--mascarar-demanda", "talvez"],
        &[
            "editar",
            ID_PROJETO,
            "--atualizar-codigo",
            "nao",
            "--simular",
        ],
        &["rastreador", ID_PROJETO, "--conexao", &gh],
        &[
            "rastreador",
            ID_PROJETO,
            "--conexao",
            &gh,
            "--chave",
            "a/b",
            "--jql",
            "x",
        ],
        &["docs", ID_PROJETO],
        &["docs", ID_PROJETO, "--remover", "--subpasta", "x"],
    ] {
        let e = rodar_em(&l.dados, args);
        assert_eq!(e.codigo, 1, "{args:?}: {}{}", e.saida, e.erros);
    }
    // Repositório que o cadastro não aceita: validação (1), e nada muda.
    let antes = cadastrado(&l.dados).unwrap();
    let e = rodar_em(
        &l.dados,
        &[
            "repositorios",
            ID_PROJETO,
            "definir",
            "--conexao",
            &gh,
            "--pasta",
            pasta,
            "--caminho",
            "sem-barra",
        ],
    );
    assert_eq!(e.codigo, 1, "{}", e.erros);
    assert_eq!(cadastrado(&l.dados).unwrap(), antes);
}

#[test]
fn listar_mostrar_editar_docs_e_mapear() {
    let l = local();
    let raiz = dunce::canonicalize(l.dir.path()).unwrap();
    let e = rodar_em(&l.dados, &["listar"]);
    assert_eq!(e.codigo, 0);
    assert!(e.saida.contains("Nenhum projeto cadastrado"), "{}", e.saida);
    cadastra(&l);
    let gh = conexao_github(&l.dados);
    let pasta = l.codigo.to_str().unwrap();
    ok(rodar_em(
        &l.dados,
        &[
            "repositorios",
            ID_PROJETO,
            "definir",
            "--conexao",
            &gh,
            "--pasta",
            pasta,
            "--json",
        ],
    ));
    // Definir de novo o mesmo repositório atualiza (a branch), não duplica.
    let r = ok(rodar_em(
        &l.dados,
        &[
            "repositorios",
            ID_PROJETO,
            "definir",
            "--url",
            REMOTO,
            "--branch",
            "dev",
            "--json",
        ],
    ));
    let codigo = r["codigo"].as_array().unwrap();
    assert_eq!(codigo.len(), 1);
    assert_eq!(codigo[0]["branch"], "dev");
    assert_eq!(codigo[0]["conexao"], gh.as_str());

    // Destino da documentação numa subpasta do repositório de código.
    let r = ok(rodar_em(
        &l.dados,
        &[
            "docs",
            ID_PROJETO,
            "--codigo",
            "github.com/exemplo/faturamento",
            "--subpasta",
            "docs/negocio",
            "--json",
        ],
    ));
    assert_eq!(r["docs"]["modo"], "subpasta");
    let r = ok(rodar_em(
        &l.dados,
        &["docs", ID_PROJETO, "--remover", "--json"],
    ));
    assert!(r.get("docs").is_none_or(Value::is_null), "{r}");

    // Opções do projeto e o que é analisado.
    let r = ok(rodar_em(
        &l.dados,
        &[
            "editar",
            ID_PROJETO,
            "--exclusao",
            "db/**",
            "--mascarar-demanda",
            "nao",
            "--atualizar-codigo",
            "nao",
            "--json",
        ],
    ));
    assert_eq!(r["projeto"]["exclusoes"], serde_json::json!(["db/**"]));
    assert_eq!(r["projeto"]["mascararDemanda"], false);
    assert_eq!(r["projeto"]["atualizarCodigo"], false);
    assert!(r["cadastrado"]["inventario"]["analisados"].is_u64());
    // --exclusao= vazia limpa a lista.
    let r = ok(rodar_em(
        &l.dados,
        &["editar", ID_PROJETO, "--exclusao=", "--json"],
    ));
    assert_eq!(r["projeto"]["exclusoes"], serde_json::json!([]));

    let lista = ok(rodar_em(&l.dados, &["listar", "--json"]));
    assert_eq!(lista[0]["id"], ID_PROJETO);
    let e = rodar_em(&l.dados, &["listar"]);
    assert!(
        e.saida
            .contains("1 pasta · 1 repositório de código · sem demandas conectadas"),
        "{}",
        e.saida
    );

    // mostrar com a configuração do Claude temporária.
    let m = mostrar_projeto(&l.dados, &recursos(&raiz), ID_PROJETO).unwrap();
    assert_eq!(m.dados["projeto"]["id"], ID_PROJETO);
    assert_eq!(m.dados["ambiente"]["pronto"], false);
    assert_eq!(m.dados["protecao"]["ligada"], false);
    assert!(m.dados["entregaveis"]["tipos"].is_array());
    assert!(
        m.texto.contains("ambiente faturamento-exemplo preparar"),
        "{}",
        m.texto
    );

    let mapa = ok(rodar_em(&l.dados, &["mapear", ID_PROJETO, "--json"]));
    assert!(mapa["modulo"]["arquivos"].as_u64().unwrap() > 0, "{mapa}");
}

#[test]
fn entregaveis_seguem_a_regra_da_tela() {
    let l = local();
    cadastra(&l);
    let vista = ok(rodar_em(&l.dados, &["entregaveis", ID_PROJETO, "--json"]));
    assert_eq!(vista["configurada"], false);
    assert!(vista["catalogo"].as_array().unwrap().len() >= 10);

    // A metodologia aplica a predefinição.
    let r = ok(rodar_em(
        &l.dados,
        &["entregaveis", ID_PROJETO, "--metodologia", "rup", "--json"],
    ));
    assert_eq!(r["entregaveis"]["metodologia"], "rup");
    assert_eq!(r["entregaveis"]["padrao"], "caso-de-uso");
    let rup = entregaveis::predefinicao(Metodologia::Rup).unwrap();
    assert_eq!(
        r["entregaveis"]["tipos"].as_array().unwrap().len(),
        rup.tipos.len()
    );

    // Mudar um tipo à mão passa para personalizado; destino de um tipo ligado.
    let r = ok(rodar_em(
        &l.dados,
        &[
            "entregaveis",
            ID_PROJETO,
            "--ligar",
            "manual",
            "--destino",
            "caso-de-uso=repositorio_docs",
            "--json",
        ],
    ));
    assert_eq!(r["entregaveis"]["metodologia"], "personalizado");
    let tipos = r["entregaveis"]["tipos"].as_array().unwrap();
    assert!(tipos.iter().any(|t| t["tipo"] == "manual"));
    let caso = tipos.iter().find(|t| t["tipo"] == "caso-de-uso").unwrap();
    assert_eq!(caso["destino"], "repositorio_docs");
    // O gravado é o que a tela lê.
    let da_tela = configuracoes::entregaveis_do_projeto(&l.dados, ID_PROJETO).unwrap();
    assert_eq!(
        serde_json::to_value(&da_tela.entregaveis).unwrap(),
        r["entregaveis"]
    );

    for args in [
        &["entregaveis", ID_PROJETO, "--ligar", "nao-existe"][..],
        &["entregaveis", ID_PROJETO, "--metodologia", "cascata"],
        &["entregaveis", ID_PROJETO, "--template", "glossario=x.md"],
        &["entregaveis", ID_PROJETO, "--destino", "manual=nuvem"],
        &[
            "entregaveis",
            ID_PROJETO,
            "--template",
            "caso-de-uso=nao-existe.md",
        ],
    ] {
        let e = rodar_em(&l.dados, args);
        assert_eq!(e.codigo, 1, "{args:?}: {}{}", e.saida, e.erros);
    }
}

#[test]
fn o_esquema_traz_o_grupo_projeto() {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let args = vec!["esquema".to_string(), "--json".to_string()];
    let codigo = rodar_com(
        GRUPOS,
        &args,
        || Err(std::io::Error::other("não deve abrir")),
        &mut o,
        &mut e,
    );
    assert_eq!(codigo, 0);
    let v: Value = serde_json::from_slice(&o).unwrap();
    let grupo = v["dados"]["grupos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["nome"] == "projeto")
        .unwrap();
    let acoes: Vec<&str> = grupo["acoes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["nome"].as_str().unwrap())
        .collect();
    assert_eq!(
        acoes,
        [
            "listar",
            "mostrar",
            "cadastrar",
            "editar",
            "repositorios",
            "rastreador",
            "docs",
            "entregaveis",
            "ambiente",
            "saude",
            "mapear",
            "descadastrar"
        ]
    );
}
