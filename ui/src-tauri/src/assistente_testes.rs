use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use cba_core::config::Config;
use cba_core::dados::DiretorioDados;
use cba_kb::Base;
use cba_session::clientes::{Ambiente, ErroExecucao, Plataforma, Saida};
use cba_tools::assistente::Motivo;

use super::*;

/// Ambiente falso: o `claude` existe em `/bin/claude` quando `com_claude`.
struct Falso {
    com_claude: bool,
}

impl Ambiente for Falso {
    fn plataforma(&self) -> Plataforma {
        Plataforma::Linux
    }
    fn var(&self, nome: &str) -> Option<OsString> {
        (nome == "PATH").then(|| "/bin".into())
    }
    fn home(&self) -> Option<PathBuf> {
        None
    }
    fn e_arquivo(&self, caminho: &Path) -> bool {
        self.com_claude && caminho == Path::new("/bin/claude")
    }
    fn e_pasta(&self, _: &Path) -> bool {
        false
    }
    fn nomes_na_pasta(&self, _: &Path) -> Vec<OsString> {
        Vec::new()
    }
    fn executar(&self, _: &Path, _: &[&str], _: Duration) -> Result<Saida, ErroExecucao> {
        Err(ErroExecucao::TempoEsgotado)
    }
}

#[test]
fn leitura_liberada_e_alteracao_fica_para_a_aprovacao() {
    let lista = comandos_de_leitura("/opt/cba", GRUPOS);
    for esperado in [
        "/opt/cba admin esquema",
        "/opt/cba admin app situacao",
        "/opt/cba admin base mostrar",
        "/opt/cba admin conexao listar",
        "/opt/cba admin conexao tipos",
        "/opt/cba admin conexao testar",
        "/opt/cba admin projeto saude",
        "/opt/cba admin acesso hosts",
        "/opt/cba admin acesso testar",
    ] {
        assert!(lista.iter().any(|c| c == esperado), "{esperado}: {lista:?}");
    }
    for proibido in [
        "criar",
        "editar",
        "remover",
        "cadastrar",
        "descadastrar",
        "configurar",
        "trocar",
        "credencial",
        "token",
        "cliente",
        "primeiro-uso",
    ] {
        assert!(
            !lista.iter().any(|c| c.ends_with(&format!(" {proibido}"))),
            "{proibido}: {lista:?}"
        );
    }
}

#[test]
fn configuracao_local_permite_leitura_e_nega_editar_os_dados() {
    let v = configuracao_local(
        "/opt/cba",
        GRUPOS,
        Path::new("/home/ana/.cba"),
        Plataforma::Linux,
    );
    let allow: Vec<&str> = v["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap())
        .collect();
    assert!(
        allow.contains(&"Bash(/opt/cba admin app situacao:*)"),
        "{allow:?}"
    );
    assert!(allow.iter().all(|r| r.starts_with("Bash(/opt/cba admin ")));
    assert_eq!(v["permissions"]["deny"][0], "Edit(//home/ana/.cba/**)");
}

#[test]
fn caminho_do_cba_com_espaco_vai_entre_aspas_e_com_barras_normais() {
    assert_eq!(comando_cba(Path::new("/opt/cba")), "/opt/cba");
    assert_eq!(
        comando_cba(Path::new(r"C:\Program Files\Ctower\cba.exe")),
        "\"C:/Program Files/Ctower/cba.exe\""
    );
}

#[test]
fn pasta_recriada_fora_dos_projetos_com_instrucoes_e_permissoes() {
    let dir = tempfile::tempdir().unwrap();
    let dados = DiretorioDados::em(dir.path().join("dados"));
    let exe = Path::new("/opt/ctower/cba");
    let pasta = dados.assistente_configuracao();
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::write(pasta.join("CLAUDE.md"), "antigo").unwrap();

    let criada = preparar_pasta(&dados, exe, Plataforma::Linux).unwrap();
    assert_eq!(criada, pasta);
    let claude_md = std::fs::read_to_string(pasta.join("CLAUDE.md")).unwrap();
    assert!(!claude_md.contains("antigo"));
    for trecho in [
        "/opt/ctower/cba admin esquema --json",
        "/opt/ctower/cba admin app situacao --json",
        "/opt/ctower/cba admin projeto saude",
        "Explique cada alteração antes de fazê-la",
        "Nunca edite à mão",
        "Nunca peça nem aceite token, senha ou chave na conversa",
        "--credencial-stdin",
    ] {
        assert!(claude_md.contains(trecho), "{trecho}");
    }
    let local: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(pasta.join(".claude/settings.local.json")).unwrap(),
    )
    .unwrap();
    assert!(
        local["permissions"]["allow"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == "Bash(/opt/ctower/cba admin projeto saude:*)")
    );
}

#[test]
fn disponivel_so_com_o_claude_code() {
    let desktop = disponibilidade(
        Some(ClientePreferido::ClaudeDesktop),
        &Falso { com_claude: true },
    );
    assert!(!desktop.disponivel);
    assert!(desktop.motivo.unwrap().contains("Claude Desktop"));

    let sem = disponibilidade(None, &Falso { com_claude: false });
    assert!(!sem.disponivel);
    assert!(!sem.orientacao.is_empty());

    let ok = disponibilidade(
        Some(ClientePreferido::TerminalEmbutido),
        &Falso { com_claude: true },
    );
    assert_eq!(
        ok,
        Disponibilidade {
            disponivel: true,
            motivo: None,
            orientacao: Vec::new()
        }
    );
}

#[test]
fn prompt_sem_base_usa_o_padrao_e_com_base_o_texto_editado() {
    let dir = tempfile::tempdir().unwrap();
    let dados = DiretorioDados::em(dir.path().join("dados"));
    let t = montar_prompt(&dados, &Motivo::PrimeiroUso).unwrap();
    assert!(t.contains("primeira configuração do app"), "{t}");
    assert!(t.contains("Base de conhecimento: não escolhida"), "{t}");

    let raiz = dir.path().join("base");
    let base = Base::criar(&raiz).unwrap();
    Config {
        base: Some(raiz),
        ..Default::default()
    }
    .gravar(&dados)
    .unwrap();
    base.gravar_texto(
        &cba_tools::assistente::arquivo(),
        "Texto da casa. {{contexto}}\n\n{{situacao}}",
    )
    .unwrap();
    let t = montar_prompt(&dados, &Motivo::Geral).unwrap();
    assert!(
        t.starts_with("Texto da casa. configuração geral do app"),
        "{t}"
    );
}

#[test]
fn prompt_so_na_conversa_nova() {
    let p = pedido_do_assistente(None, || Ok("oi".into())).unwrap();
    assert_eq!(p.prompt_inicial.as_deref(), Some("oi"));
    let p = pedido_do_assistente(
        Some(PedidoClaude {
            prompt_inicial: Some("da tela".into()),
            retomada: Retomada::Continuar,
            ..Default::default()
        }),
        || panic!("não monta o prompt ao continuar"),
    )
    .unwrap();
    assert_eq!(p.prompt_inicial, None);
    assert_eq!(p.retomada, Retomada::Continuar);
}
